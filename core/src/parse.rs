//! 유튜브 페이지에서 필요한 값만 뽑아내는 순수 함수들.
//! 네트워크와 분리돼 있어서 테스트로 검증할 수 있어요.

use chrono::{DateTime, TimeZone, Utc};
use once_cell::sync::Lazy;
use regex::Regex;

macro_rules! re {
    ($name:ident, $pat:expr) => {
        static $name: Lazy<Regex> = Lazy::new(|| Regex::new($pat).unwrap());
    };
}

re!(CANON_WATCH, r#"<link rel="canonical" href="https://www\.youtube\.com/watch\?v=([\w-]{11})""#);
re!(CANON_CHANNEL, r#"<link rel="canonical" href="https://www\.youtube\.com/channel/(UC[\w-]{22})""#);
re!(EXTERNAL_ID, r#""externalId"\s*:\s*"(UC[\w-]{22})""#);
re!(OG_TITLE, r#"<meta property="og:title" content="([^"]*)""#);
re!(OG_IMAGE, r#"<meta property="og:image" content="([^"]*)""#);
re!(META_TITLE, r#"<meta name="title" content="([^"]*)""#);
re!(IS_LIVE_NOW, r#""isLiveNow"\s*:\s*true"#);
re!(IS_UPCOMING, r#""isUpcoming"\s*:\s*true"#);
re!(LIVE_CONTENT_TRUE, r#""isLiveContent"\s*:\s*true"#);
re!(LIVE_CONTENT_FALSE, r#""isLiveContent"\s*:\s*false"#);
re!(SCHEDULED, r#""scheduledStartTime"\s*:\s*"(\d+)""#);
re!(START_TS, r#""startTimestamp"\s*:\s*"([^"]+)""#);
re!(ENTRY, r#"(?s)<entry>(.*?)</entry>"#);
re!(FEED_ID, r#"<yt:videoId>([\w-]{11})</yt:videoId>"#);
re!(FEED_TITLE, r#"(?s)<media:title>(.*?)</media:title>"#);
re!(FEED_PUBLISHED, r#"<published>([^<]+)</published>"#);
re!(HANDLE, r#"^@[\w.\-·]{3,30}$"#);
re!(URL_HANDLE, r#"youtube\.com/(@[^/?#\s]+)"#);
re!(URL_CHANNEL, r#"youtube\.com/channel/(UC[\w-]{22})"#);

/// 페이지가 정상적인 유튜브 페이지인지 (동의 화면, 차단 화면이 아닌지)
pub fn looks_like_youtube(html: &str) -> bool {
    html.contains("ytInitialData") || html.contains("ytInitialPlayerResponse") || CANON_CHANNEL.is_match(html)
}

pub fn html_decode(s: &str) -> String {
    let mut out = s
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">");
    // 숫자 엔티티
    static NUM: Lazy<Regex> = Lazy::new(|| Regex::new(r"&#(x?)([0-9a-fA-F]+);").unwrap());
    out = NUM
        .replace_all(&out, |c: &regex::Captures| {
            let radix = if &c[1] == "x" { 16 } else { 10 };
            u32::from_str_radix(&c[2], radix)
                .ok()
                .and_then(char::from_u32)
                .map(|ch| ch.to_string())
                .unwrap_or_default()
        })
        .into_owned();
    out.replace("&amp;", "&")
}

fn cap1(re: &Regex, s: &str) -> Option<String> {
    re.captures(s).map(|c| c[1].to_string())
}

#[derive(Debug, Clone, PartialEq)]
pub struct LiveNow {
    pub video_id: String,
    pub title: String,
    pub started_at: Option<DateTime<Utc>>,
}

/// `/@handle/live` 페이지 → 지금 라이브 중이면 그 방송
pub fn parse_live_page(html: &str) -> Option<LiveNow> {
    let id = cap1(&CANON_WATCH, html)?;
    if !IS_LIVE_NOW.is_match(html) || LIVE_CONTENT_FALSE.is_match(html) {
        return None;
    }
    Some(LiveNow {
        video_id: id,
        title: cap1(&META_TITLE, html).map(|t| html_decode(&t)).unwrap_or_default(),
        started_at: cap1(&START_TS, html).and_then(|t| DateTime::parse_from_rfc3339(&t).ok()).map(|d| d.with_timezone(&Utc)),
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelInfo {
    pub id: Option<String>,
    pub name: Option<String>,
    pub avatar: Option<String>,
}

pub fn parse_channel_page(html: &str) -> ChannelInfo {
    ChannelInfo {
        id: cap1(&CANON_CHANNEL, html).or_else(|| cap1(&EXTERNAL_ID, html)),
        name: cap1(&OG_TITLE, html).map(|t| html_decode(&t)),
        avatar: cap1(&OG_IMAGE, html),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedItem {
    pub video_id: String,
    pub title: String,
    pub published: Option<DateTime<Utc>>,
}

pub fn parse_feed(xml: &str) -> Vec<FeedItem> {
    ENTRY
        .captures_iter(xml)
        .filter_map(|c| {
            let e = &c[1];
            Some(FeedItem {
                video_id: cap1(&FEED_ID, e)?,
                title: cap1(&FEED_TITLE, e).map(|t| html_decode(&t)).unwrap_or_default(),
                published: cap1(&FEED_PUBLISHED, e)
                    .and_then(|t| DateTime::parse_from_rfc3339(&t).ok())
                    .map(|d| d.with_timezone(&Utc)),
            })
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct VideoInfo {
    pub title: String,
    pub is_upcoming: bool,
    pub is_live_now: bool,
    pub is_live_content: bool,
    pub start: Option<DateTime<Utc>>,
}

pub fn parse_watch_page(html: &str) -> VideoInfo {
    let start = cap1(&SCHEDULED, html)
        .and_then(|s| s.parse::<i64>().ok())
        .and_then(|s| Utc.timestamp_opt(s, 0).single())
        .or_else(|| {
            cap1(&START_TS, html)
                .and_then(|t| DateTime::parse_from_rfc3339(&t).ok())
                .map(|d| d.with_timezone(&Utc))
        });
    VideoInfo {
        title: cap1(&META_TITLE, html).map(|t| html_decode(&t)).unwrap_or_default(),
        is_upcoming: IS_UPCOMING.is_match(html),
        is_live_now: IS_LIVE_NOW.is_match(html),
        is_live_content: LIVE_CONTENT_TRUE.is_match(html),
        start,
    }
}

/// 사용자가 붙여넣은 값 → `@handle` 또는 `channel/UC…` 경로
pub fn normalize_channel_input(input: &str) -> Option<String> {
    let s = input.trim();
    if let Some(h) = cap1(&URL_HANDLE, s) {
        let decoded = percent_decode(&h);
        return Some(decoded);
    }
    if let Some(id) = cap1(&URL_CHANNEL, s) {
        return Some(format!("channel/{id}"));
    }
    if s.starts_with("UC") && s.len() == 24 {
        return Some(format!("channel/{s}"));
    }
    let h = if s.starts_with('@') { s.to_string() } else { format!("@{s}") };
    if HANDLE.is_match(&h) || (h.len() > 1 && !h.contains(char::is_whitespace) && !h.contains('/')) {
        return Some(h);
    }
    None
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIVE: &str = r#"<html><script>var ytInitialData = {};</script>
<link rel="canonical" href="https://www.youtube.com/watch?v=AbCdEfGhIj0">
<meta name="title" content="리센느 라이브 &amp; 토크">
"isLiveContent":true,"liveBroadcastDetails":{"isLiveNow":true,"startTimestamp":"2026-12-14T11:00:05+00:00"}</html>"#;

    #[test]
    fn live_page_detected() {
        let l = parse_live_page(LIVE).unwrap();
        assert_eq!(l.video_id, "AbCdEfGhIj0");
        assert_eq!(l.title, "리센느 라이브 & 토크");
        assert_eq!(l.started_at.unwrap().to_rfc3339(), "2026-12-14T11:00:05+00:00");
        assert!(looks_like_youtube(LIVE));
    }

    #[test]
    fn premiere_is_not_live() {
        let p = LIVE.replace("\"isLiveContent\":true", "\"isLiveContent\":false");
        assert!(parse_live_page(&p).is_none());
    }

    #[test]
    fn offline_channel_page() {
        let off = r#"ytInitialData <link rel="canonical" href="https://www.youtube.com/channel/UCabcdefghijklmnopqrstuv">"#;
        assert!(parse_live_page(off).is_none());
        assert_eq!(parse_channel_page(off).id.as_deref(), Some("UCabcdefghijklmnopqrstuv"));
    }

    #[test]
    fn consent_page_flagged() {
        assert!(!looks_like_youtube("<html>Before you continue to YouTube</html>"));
    }

    #[test]
    fn feed_and_watch() {
        let xml = r#"<feed><entry><yt:videoId>zzzzzzzzzz1</yt:videoId><published>2026-12-13T09:00:00+00:00</published><media:title>원이 &#39;새 영상&#39;</media:title></entry>
<entry><yt:videoId>zzzzzzzzzz2</yt:videoId><media:title>둘</media:title></entry></feed>"#;
        let f = parse_feed(xml);
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].title, "원이 '새 영상'");
        let w = parse_watch_page(r#"<meta name="title" content="t">"isUpcoming":true,"scheduledStartTime":"1797260400","isLiveContent":false"#);
        assert!(w.is_upcoming && !w.is_live_content && !w.is_live_now);
        assert_eq!(w.start.unwrap().timestamp(), 1797260400);
    }

    #[test]
    fn channel_inputs() {
        assert_eq!(normalize_channel_input("https://www.youtube.com/@RESCENE_official/videos").unwrap(), "@RESCENE_official");
        assert_eq!(normalize_channel_input("RESCENE_official").unwrap(), "@RESCENE_official");
        assert_eq!(normalize_channel_input(" @helloiamwoninicetomeetyou ").unwrap(), "@helloiamwoninicetomeetyou");
        assert_eq!(
            normalize_channel_input("https://youtube.com/channel/UCabcdefghijklmnopqrstuv").unwrap(),
            "channel/UCabcdefghijklmnopqrstuv"
        );
        assert_eq!(normalize_channel_input("https://www.youtube.com/@%EB%A6%AC%EC%84%BC%EB%8A%90").unwrap(), "@리센느");
        assert!(normalize_channel_input("hello world").is_none());
    }
}
