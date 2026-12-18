//! 감지 엔진: 설정과 상태를 들고, 한 번 돌 때마다(tick) 채널들을 확인해 새 알림을 돌려줘요.
//! 창·트레이 같은 화면 쪽과는 분리돼 있어요.

pub mod fetch;
pub mod model;
pub mod parse;

use chrono::{DateTime, Duration, Utc};
use fetch::Fetcher;
use model::*;
use std::collections::{BTreeMap, HashSet};

/// 연속 몇 번 실패하면 "감지 실패"로 보여줄지
const ERROR_AFTER: u32 = 3;
/// 한 번 돌 때 새로 확인할 영상 수 (요청을 아끼려고)
const NEW_VIDEOS_PER_TICK: usize = 5;
/// 처음 등록한 채널에서 이보다 오래된 영상은 확인 안 함
const FIRST_SCAN_DAYS: i64 = 14;
/// 마킹할 때 반응 시간만큼 앞당기기
const MARK_LEAD_SEC: i64 = 10;
const HISTORY_MAX: usize = 300;
const MARKS_MAX: usize = 2000;

#[derive(Debug, Clone, Default)]
pub struct Runtime {
    pub status: Option<ChannelStatus>,
    pub on_air: Option<OnAir>,
    pub last_checked: Option<DateTime<Utc>>,
    pub error: Option<String>,
    pub failures: u32,
}

#[derive(Clone)]
pub struct Engine {
    /// 채널을 실패로 표시하진 않지만 기록해 둘 오류 (채널, 내용). 한 번 돌 때마다 비워요.
    pub soft_errors: Vec<(String, String)>,
    pub settings: Settings,
    pub state: State,
    pub runtime: BTreeMap<String, Runtime>,
    pub last_run: Option<DateTime<Utc>>,
}

pub fn channel_url(handle: &str) -> String {
    format!("https://www.youtube.com/{handle}")
}

impl Engine {
    pub fn new(settings: Settings, state: State) -> Self {
        Self { soft_errors: vec![], settings, state, runtime: BTreeMap::new(), last_run: None }
    }

    fn display_name(&self, handle: &str) -> String {
        let cfg = self.settings.channels.iter().find(|c| c.handle == handle);
        cfg.and_then(|c| c.name.clone().filter(|n| !n.trim().is_empty()))
            .or_else(|| self.state.channels.get(handle).and_then(|c| c.name.clone()))
            .unwrap_or_else(|| handle.trim_start_matches("channel/").to_string())
    }

    fn alert_once(&mut self, key: String, ev: AlertEvent, out: &mut Vec<AlertEvent>) {
        if self.state.alerted.contains_key(&key) {
            return;
        }
        self.state.alerted.insert(key, ev.at);
        self.state.history.insert(0, ev.clone());
        self.state.history.truncate(HISTORY_MAX);
        out.push(ev);
    }

    fn make_event(&self, kind: AlertKind, handle: &str, title: &str, video_id: &str, now: DateTime<Utc>, start: Option<DateTime<Utc>>) -> AlertEvent {
        AlertEvent {
            id: format!("{}:{}", kind_key(kind), video_id),
            kind,
            handle: handle.into(),
            channel: self.display_name(handle),
            title: title.into(),
            video_id: video_id.into(),
            url: watch_url(video_id),
            thumb: thumb(video_id),
            at: now,
            start,
        }
    }

    /// 채널 정보(UC id, 이름, 프로필)를 한 번만 받아와요.
    async fn ensure_info(&mut self, f: &dyn Fetcher, handle: &str) -> Result<(), String> {
        if self.state.channels.get(handle).map_or(false, |c| c.id.is_some()) {
            return Ok(());
        }
        let html = f.get(&channel_url(handle)).await.map_err(|e| format!("채널 정보: {e}"))?;
        if !parse::looks_like_youtube(&html) {
            return Err("유튜브 페이지를 읽지 못함".into());
        }
        let info = parse::parse_channel_page(&html);
        if info.id.is_none() {
            return Err("채널 정보를 찾지 못함".into());
        }
        self.state.channels.insert(
            handle.into(),
            ChannelCache { id: info.id, name: info.name, avatar: info.avatar },
        );
        Ok(())
    }

    /// 채널 하나를 확인해요. 실패하면 이유를 돌려줘요.
    async fn check_channel(&mut self, f: &dyn Fetcher, cfg: &ChannelCfg, now: DateTime<Utc>, out: &mut Vec<AlertEvent>) -> Result<Option<OnAir>, String> {
        self.ensure_info(f, &cfg.handle).await?;
        let mut on_air = None;

        if cfg.live {
            let html = f.get(&format!("{}/live", channel_url(&cfg.handle))).await.map_err(|e| format!("라이브 확인: {e}"))?;
            if !parse::looks_like_youtube(&html) {
                return Err("유튜브 페이지 구조가 바뀌었거나 접속이 막힘".into());
            }
            if let Some(l) = parse::parse_live_page(&html) {
                let ev = self.make_event(AlertKind::Live, &cfg.handle, &l.title, &l.video_id, now, l.started_at);
                self.alert_once(format!("live:{}", l.video_id), ev, out);
                on_air = Some(OnAir {
                    url: watch_url(&l.video_id),
                    thumb: thumb(&l.video_id),
                    video_id: l.video_id,
                    title: l.title,
                    started_at: l.started_at,
                });
            }
        }

        if cfg.premiere {
            match self.check_premieres(f, cfg, now, out).await {
                Ok(Some(p)) => {
                    on_air.get_or_insert(p);
                }
                Ok(None) => {}
                // 라이브는 확인됐으면 최초 공개 쪽 실패는 다음 확인 때 다시 시도
                Err(e) if cfg.live => self.soft_errors.push((cfg.handle.clone(), e)),
                Err(e) => return Err(e),
            }
        }
        Ok(on_air)
    }

    async fn check_premieres(&mut self, f: &dyn Fetcher, cfg: &ChannelCfg, now: DateTime<Utc>, out: &mut Vec<AlertEvent>) -> Result<Option<OnAir>, String> {
        let handle = cfg.handle.clone();
        let Some(cid) = self.state.channels.get(&handle).and_then(|c| c.id.clone()) else {
            return Ok(None);
        };
        let xml = f.get(&format!("https://www.youtube.com/feeds/videos.xml?channel_id={cid}")).await.map_err(|e| format!("새 영상 목록: {e}"))?;
        let feed = parse::parse_feed(&xml);
        let first_scan = !self.state.seen.values().any(|h| h == &handle);

        let mut checked = 0;
        for item in &feed {
            if self.state.seen.contains_key(&item.video_id) || self.state.pending.contains_key(&item.video_id) {
                continue;
            }
            if first_scan && item.published.map_or(false, |p| now - p > Duration::days(FIRST_SCAN_DAYS)) {
                self.state.seen.insert(item.video_id.clone(), handle.clone());
                continue;
            }
            if checked >= NEW_VIDEOS_PER_TICK {
                break;
            }
            checked += 1;
            let vi = parse::parse_watch_page(&f.get(&watch_url(&item.video_id)).await.map_err(|e| format!("영상 확인: {e}"))?);
            if !vi.is_live_content && (vi.is_upcoming || vi.is_live_now) {
                let title = if vi.title.is_empty() { item.title.clone() } else { vi.title.clone() };
                self.state.pending.insert(
                    item.video_id.clone(),
                    Pending { handle: handle.clone(), title, start: vi.start, status: PendingStatus::Scheduled, last_check: now },
                );
                self.update_premiere(&item.video_id, &vi, now, out);
            } else {
                self.state.seen.insert(item.video_id.clone(), handle.clone());
            }
        }

        // 기다리는 최초 공개 다시 확인: 시작 90초 전부터, 아니면 30분마다
        let ids: Vec<String> = self.state.pending.iter().filter(|(_, p)| p.handle == handle).map(|(k, _)| k.clone()).collect();
        for id in ids {
            let p = self.state.pending[&id].clone();
            let fresh = (now - p.last_check).num_seconds() < 5;
            let due = p.status == PendingStatus::Playing
                || p.start.map_or(true, |s| now >= s - Duration::seconds(90))
                || (now - p.last_check).num_minutes() >= 30;
            if fresh || !due {
                continue;
            }
            let vi = parse::parse_watch_page(&f.get(&watch_url(&id)).await.map_err(|e| format!("최초 공개 확인: {e}"))?);
            self.state.pending.get_mut(&id).unwrap().last_check = now;
            self.update_premiere(&id, &vi, now, out);
        }

        // 피드에서 빠진 영상은 기억에서 지워요
        let in_feed: HashSet<&str> = feed.iter().map(|i| i.video_id.as_str()).collect();
        self.state.seen.retain(|k, h| h != &handle || in_feed.contains(k.as_str()));

        Ok(self.state.pending.iter().find(|(_, p)| p.handle == handle && p.status == PendingStatus::Playing).map(|(id, p)| OnAir {
            video_id: id.clone(),
            title: p.title.clone(),
            url: watch_url(id),
            thumb: thumb(id),
            started_at: p.start,
        }))
    }

    fn update_premiere(&mut self, id: &str, vi: &parse::VideoInfo, now: DateTime<Utc>, out: &mut Vec<AlertEvent>) {
        let Some(p) = self.state.pending.get_mut(id) else { return };
        if !vi.title.is_empty() {
            p.title = vi.title.clone();
        }
        if vi.start.is_some() {
            p.start = vi.start;
        }
        let p = p.clone();
        if vi.is_live_now {
            self.state.pending.get_mut(id).unwrap().status = PendingStatus::Playing;
            let ev = self.make_event(AlertKind::PremiereStart, &p.handle, &p.title, id, now, p.start);
            self.alert_once(format!("pstart:{id}"), ev, out);
        } else if vi.is_upcoming {
            if self.settings.alert_scheduled {
                let ev = self.make_event(AlertKind::PremiereScheduled, &p.handle, &p.title, id, now, p.start);
                self.alert_once(format!("psched:{id}"), ev, out);
            }
            if p.start.map_or(false, |s| now > s + Duration::hours(6)) {
                self.state.pending.remove(id);
                self.state.seen.insert(id.into(), p.handle);
            }
        } else {
            self.state.pending.remove(id);
            self.state.seen.insert(id.into(), p.handle);
        }
    }

    /// 켜져 있는 모든 채널을 한 번 확인해요.
    pub async fn tick(&mut self, f: &dyn Fetcher, now: DateTime<Utc>) -> Vec<AlertEvent> {
        let mut out = vec![];
        self.soft_errors.clear();
        let channels: Vec<ChannelCfg> = self.settings.channels.iter().filter(|c| c.enabled).cloned().collect();
        for cfg in channels {
            let result = self.check_channel(f, &cfg, now, &mut out).await;
            let rt = self.runtime.entry(cfg.handle.clone()).or_default();
            rt.last_checked = Some(now);
            match result {
                Ok(on_air) => {
                    rt.failures = 0;
                    rt.error = None;
                    rt.status = Some(match &on_air {
                        Some(a) if self.state.pending.contains_key(&a.video_id) => ChannelStatus::Premiere,
                        Some(_) => ChannelStatus::Live,
                        None => ChannelStatus::Idle,
                    });
                    if on_air.is_some() {
                        self.state.channels.entry(cfg.handle.clone()).or_default();
                    }
                    rt.on_air = on_air;
                }
                Err(e) => {
                    rt.failures += 1;
                    rt.error = Some(e);
                    if rt.failures >= ERROR_AFTER {
                        rt.status = Some(ChannelStatus::Error);
                        rt.on_air = None;
                    }
                }
            }
        }
        let limit = now - Duration::days(30);
        self.state.alerted.retain(|_, t| *t > limit);
        self.last_run = Some(now);
        out
    }

    /// 잠금 없이 확인을 돌린 복사본(done)을 지금 상태에 합쳐요.
    /// 확인하는 동안 바뀐 설정·마킹은 지금 것을 지켜요.
    pub fn merge_tick(&mut self, done: Engine) {
        let marks = std::mem::take(&mut self.state.marks);
        let current: Vec<String> = self.settings.channels.iter().map(|c| c.handle.clone()).collect();
        self.state = done.state;
        self.state.marks = marks;
        self.runtime = done.runtime;
        self.last_run = done.last_run;
        let gone: Vec<String> = done.settings.channels.iter().map(|c| c.handle.clone()).filter(|h| !current.contains(h)).collect();
        for h in gone {
            self.remove_channel(&h);
        }
    }

    pub fn clear_history(&mut self) {
        self.state.history.clear();
    }

    pub fn last_live(&self, handle: &str) -> Option<DateTime<Utc>> {
        self.state
            .history
            .iter()
            .find(|e| e.handle == handle && matches!(e.kind, AlertKind::Live | AlertKind::PremiereStart))
            .map(|e| e.at)
    }

    pub fn snapshot(&self, next_run: Option<DateTime<Utc>>, checking: bool, version: &str) -> Snapshot {
        let channels = self
            .settings
            .channels
            .iter()
            .map(|c| {
                let rt = self.runtime.get(&c.handle).cloned().unwrap_or_default();
                let cache = self.state.channels.get(&c.handle);
                ChannelView {
                    handle: c.handle.clone(),
                    name: self.display_name(&c.handle),
                    avatar: cache.and_then(|x| x.avatar.clone()),
                    enabled: c.enabled,
                    live: c.live,
                    premiere: c.premiere,
                    status: if !c.enabled { ChannelStatus::Idle } else { rt.status.unwrap_or(ChannelStatus::Waiting) },
                    on_air: rt.on_air,
                    last_checked: rt.last_checked,
                    last_live: self.last_live(&c.handle),
                    error: rt.error,
                    failures: rt.failures,
                }
            })
            .collect();
        let mut upcoming: Vec<UpcomingView> = self
            .state
            .pending
            .iter()
            .filter(|(_, p)| self.settings.channels.iter().any(|c| c.handle == p.handle))
            .map(|(id, p)| UpcomingView {
                video_id: id.clone(),
                handle: p.handle.clone(),
                channel: self.display_name(&p.handle),
                title: p.title.clone(),
                url: watch_url(id),
                thumb: thumb(id),
                start: p.start,
                playing: p.status == PendingStatus::Playing,
            })
            .collect();
        upcoming.sort_by_key(|u| (!u.playing, u.start));
        Snapshot {
            channels,
            upcoming,
            history: self.state.history.clone(),
            marks: self
                .state
                .marks
                .iter()
                .map(|m| MarkView { url: m.url(), thumb: thumb(&m.video_id), mark: m.clone() })
                .collect(),
            settings: self.settings.clone(),
            last_run: self.last_run,
            next_run,
            checking,
            version: version.into(),
        }
    }

    /// 지금 켜진 방송의 이 순간을 기록해요.
    pub fn add_mark(&mut self, now: DateTime<Utc>, handle: Option<&str>) -> Result<Mark, String> {
        let (h, air) = self
            .settings
            .channels
            .iter()
            .filter(|c| handle.map_or(true, |h| h == c.handle))
            .find_map(|c| self.runtime.get(&c.handle).and_then(|r| r.on_air.clone()).map(|a| (c.handle.clone(), a)))
            .ok_or_else(|| "지금 켜진 방송이 없어요".to_string())?;
        let offset = air.started_at.map(|s| ((now - s).num_seconds() - MARK_LEAD_SEC).max(0));
        let mark = Mark {
            id: format!("{}-{}", air.video_id, now.timestamp_millis()),
            at: now,
            channel: self.display_name(&h),
            handle: h,
            title: air.title,
            video_id: air.video_id,
            offset_sec: offset,
            note: String::new(),
        };
        self.state.marks.insert(0, mark.clone());
        self.state.marks.truncate(MARKS_MAX);
        Ok(mark)
    }

    pub fn update_mark_note(&mut self, id: &str, note: &str) -> bool {
        match self.state.marks.iter_mut().find(|m| m.id == id) {
            Some(m) => {
                m.note = note.chars().take(500).collect();
                true
            }
            None => false,
        }
    }

    pub fn delete_mark(&mut self, id: &str) {
        self.state.marks.retain(|m| m.id != id);
    }

    pub fn add_channel(&mut self, input: &str) -> Result<String, String> {
        let handle = parse::normalize_channel_input(input).ok_or("유튜브 채널 주소나 @핸들을 넣어주세요")?;
        if self.settings.channels.iter().any(|c| c.handle.eq_ignore_ascii_case(&handle)) {
            return Err("이미 추가된 채널이에요".into());
        }
        self.settings.channels.push(ChannelCfg { handle: handle.clone(), name: None, live: true, premiere: true, enabled: true });
        Ok(handle)
    }

    pub fn remove_channel(&mut self, handle: &str) {
        self.settings.channels.retain(|c| c.handle != handle);
        self.runtime.remove(handle);
        self.state.pending.retain(|_, p| p.handle != handle);
        self.state.seen.retain(|_, h| h != handle);
    }

    pub fn set_settings(&mut self, mut s: Settings) {
        s.interval_sec = s.interval_sec.clamp(30, 600);
        s.popup_seconds = s.popup_seconds.clamp(5, 120);
        let removed: Vec<String> = self
            .settings
            .channels
            .iter()
            .filter(|c| !s.channels.iter().any(|n| n.handle == c.handle))
            .map(|c| c.handle.clone())
            .collect();
        self.settings = s;
        for h in removed {
            self.remove_channel(&h);
        }
    }

    pub fn test_event(&self, now: DateTime<Utc>) -> AlertEvent {
        let (handle, title, vid) = self
            .settings
            .channels
            .first()
            .map(|c| {
                let h = c.handle.clone();
                let last = self.state.history.iter().find(|e| e.handle == h);
                (h, last.map(|e| e.title.clone()), last.map(|e| e.video_id.clone()))
            })
            .unwrap_or(("@ONSCENE".into(), None, None));
        let mut ev = self.make_event(AlertKind::Test, &handle, &title.unwrap_or_else(|| "테스트 알림이에요".into()), &vid.unwrap_or_default(), now, None);
        ev.id = format!("test:{}", now.timestamp_millis());
        if ev.video_id.is_empty() {
            ev.url = channel_url(&handle);
            ev.thumb = String::new();
        }
        ev
    }
}

fn kind_key(k: AlertKind) -> &'static str {
    match k {
        AlertKind::Live => "live",
        AlertKind::PremiereStart => "pstart",
        AlertKind::PremiereScheduled => "psched",
        AlertKind::Test => "test",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use std::sync::Mutex;

    struct Fake {
        pages: Mutex<BTreeMap<String, Result<String, String>>>,
        hits: Mutex<Vec<String>>,
    }
    impl Fake {
        fn new() -> Self {
            Self { pages: Mutex::new(BTreeMap::new()), hits: Mutex::new(vec![]) }
        }
        fn set(&self, url: &str, body: &str) {
            self.pages.lock().unwrap().insert(url.into(), Ok(body.into()));
        }
        fn fail(&self, url: &str) {
            self.pages.lock().unwrap().insert(url.into(), Err("인터넷 연결 안 됨".into()));
        }
    }
    #[async_trait]
    impl Fetcher for Fake {
        async fn get(&self, url: &str) -> Result<String, String> {
            self.hits.lock().unwrap().push(url.into());
            self.pages.lock().unwrap().get(url).cloned().unwrap_or(Err(format!("no page {url}")))
        }
    }

    const CID: &str = "UCabcdefghijklmnopqrstuv";

    fn base(fake: &Fake) {
        fake.set(
            "https://www.youtube.com/@RESCENE_official",
            &format!(r#"ytInitialData <link rel="canonical" href="https://www.youtube.com/channel/{CID}"><meta property="og:title" content="RESCENE">"#),
        );
        fake.set("https://www.youtube.com/@RESCENE_official/live", "ytInitialData offline");
        fake.set(&format!("https://www.youtube.com/feeds/videos.xml?channel_id={CID}"), "<feed></feed>");
    }

    fn engine() -> Engine {
        let mut e = Engine::new(Settings::default(), State::default());
        e.add_channel("https://www.youtube.com/@RESCENE_official").unwrap();
        e
    }

    fn live_html(id: &str) -> String {
        format!(
            r#"ytInitialData <link rel="canonical" href="https://www.youtube.com/watch?v={id}"><meta name="title" content="라이브">"isLiveContent":true,"isLiveNow":true,"startTimestamp":"2026-12-14T11:00:00+00:00""#
        )
    }

    #[tokio::test]
    async fn live_alerts_once() {
        let fake = Fake::new();
        base(&fake);
        let mut e = engine();
        let t0: DateTime<Utc> = "2026-12-14T11:05:00Z".parse().unwrap();
        assert!(e.tick(&fake, t0).await.is_empty());
        assert_eq!(e.snapshot(None, false, "")
            .channels[0].status, ChannelStatus::Idle);

        fake.set("https://www.youtube.com/@RESCENE_official/live", &live_html("LIVEVIDEO01"));
        let a = e.tick(&fake, t0 + Duration::minutes(1)).await;
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].kind, AlertKind::Live);
        assert_eq!(a[0].channel, "RESCENE");
        // 1분 뒤에도 같은 방송이면 다시 알리지 않음
        assert!(e.tick(&fake, t0 + Duration::minutes(2)).await.is_empty());
        let s = e.snapshot(None, false, "");
        assert_eq!(s.channels[0].status, ChannelStatus::Live);
        assert_eq!(s.history.len(), 1);

        // 마킹: 11:07 - 11:00 = 420초, 반응 시간 10초 앞당김
        let m = e.add_mark(t0 + Duration::minutes(2), None).unwrap();
        assert_eq!(m.offset_sec, Some(410));
        assert_eq!(m.url(), "https://www.youtube.com/watch?v=LIVEVIDEO01&t=410s");
    }

    #[tokio::test]
    async fn errors_show_after_three_failures() {
        let fake = Fake::new();
        base(&fake);
        let mut e = engine();
        let t0 = Utc::now();
        e.tick(&fake, t0).await;
        fake.fail("https://www.youtube.com/@RESCENE_official/live");
        e.tick(&fake, t0).await;
        e.tick(&fake, t0).await;
        assert_eq!(e.snapshot(None, false, "").channels[0].status, ChannelStatus::Idle);
        e.tick(&fake, t0).await;
        let c = &e.snapshot(None, false, "").channels[0];
        assert_eq!(c.status, ChannelStatus::Error);
        assert_eq!(c.error.as_deref(), Some("라이브 확인: 인터넷 연결 안 됨"));
        // 다시 되면 바로 복구
        fake.set("https://www.youtube.com/@RESCENE_official/live", "ytInitialData offline");
        e.tick(&fake, t0).await;
        assert_eq!(e.snapshot(None, false, "").channels[0].status, ChannelStatus::Idle);
    }

    #[tokio::test]
    async fn consent_page_counts_as_failure() {
        let fake = Fake::new();
        base(&fake);
        fake.set("https://www.youtube.com/@RESCENE_official/live", "Before you continue");
        let mut e = engine();
        for _ in 0..3 {
            e.tick(&fake, Utc::now()).await;
        }
        assert_eq!(e.snapshot(None, false, "").channels[0].status, ChannelStatus::Error);
    }

    #[tokio::test]
    async fn premiere_flow() {
        let fake = Fake::new();
        base(&fake);
        let mut e = engine();
        e.settings.channels[0].live = false;
        let t0: DateTime<Utc> = "2026-12-14T09:00:00Z".parse().unwrap();
        let start = t0 + Duration::hours(2);
        fake.set(
            &format!("https://www.youtube.com/feeds/videos.xml?channel_id={CID}"),
            "<feed><entry><yt:videoId>PREMIERE001</yt:videoId><published>2026-12-14T08:00:00+00:00</published><media:title>뮤비</media:title></entry>\
             <entry><yt:videoId>OLDVIDEO001</yt:videoId><published>2026-10-01T08:00:00+00:00</published><media:title>옛날</media:title></entry></feed>",
        );
        let upcoming = format!(r#"<meta name="title" content="뮤비 최초 공개">"isUpcoming":true,"isLiveContent":false,"scheduledStartTime":"{}""#, start.timestamp());
        fake.set("https://www.youtube.com/watch?v=PREMIERE001", &upcoming);

        let a = e.tick(&fake, t0).await;
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].kind, AlertKind::PremiereScheduled);
        // 오래된 영상은 첫 확인 때 요청 없이 넘어감
        assert!(!fake.hits.lock().unwrap().iter().any(|u| u.contains("OLDVIDEO001")));
        let s = e.snapshot(None, false, "");
        assert_eq!(s.upcoming.len(), 1);
        assert_eq!(s.upcoming[0].start, Some(start));

        // 시작 전에는 30분 안에 다시 확인하지 않음
        fake.hits.lock().unwrap().clear();
        e.tick(&fake, t0 + Duration::minutes(10)).await;
        assert!(!fake.hits.lock().unwrap().iter().any(|u| u.contains("watch?v=PREMIERE001")));

        // 시작하면 알림
        fake.set(
            "https://www.youtube.com/watch?v=PREMIERE001",
            r#"<meta name="title" content="뮤비 최초 공개">"isLiveNow":true,"isLiveContent":false"#,
        );
        let a = e.tick(&fake, start + Duration::seconds(30)).await;
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].kind, AlertKind::PremiereStart);
        assert_eq!(e.snapshot(None, false, "").channels[0].status, ChannelStatus::Premiere);

        // 끝나면 목록에서 빠짐
        fake.set("https://www.youtube.com/watch?v=PREMIERE001", r#"<meta name="title" content="뮤비">"isLiveContent":false"#);
        assert!(e.tick(&fake, start + Duration::minutes(5)).await.is_empty());
        let s = e.snapshot(None, false, "");
        assert!(s.upcoming.is_empty());
        assert_eq!(s.channels[0].status, ChannelStatus::Idle);
    }

    #[tokio::test]
    async fn feed_failure_does_not_break_live() {
        let fake = Fake::new();
        base(&fake);
        fake.fail(&format!("https://www.youtube.com/feeds/videos.xml?channel_id={CID}"));
        fake.set("https://www.youtube.com/@RESCENE_official/live", &live_html("LIVEVIDEO02"));
        let mut e = engine();
        for _ in 0..4 {
            e.tick(&fake, Utc::now()).await;
        }
        let c = &e.snapshot(None, false, "").channels[0];
        assert_eq!(c.status, ChannelStatus::Live);
        assert!(e.soft_errors[0].1.starts_with("새 영상 목록"));
    }

    #[test]
    fn mark_without_live_fails() {
        let mut e = engine();
        assert_eq!(e.add_mark(Utc::now(), None).unwrap_err(), "지금 켜진 방송이 없어요");
    }

    #[test]
    fn duplicate_channel_rejected() {
        let mut e = engine();
        assert!(e.add_channel("@rescene_official").is_err());
        assert!(e.add_channel("not a channel").is_err());
    }

    #[test]
    fn settings_roundtrip_and_defaults() {
        let s: Settings = serde_json::from_str(r#"{"channels":[{"handle":"@x"}]}"#).unwrap();
        assert_eq!(s.interval_sec, 60);
        assert!(s.channels[0].live && s.channels[0].premiere && s.channels[0].enabled);
    }
}
