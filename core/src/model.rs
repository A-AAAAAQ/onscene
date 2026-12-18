use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChannelCfg {
    /// `@handle` 또는 `channel/UC…`
    pub handle: String,
    /// 사용자가 붙인 이름 (비우면 채널 이름 사용)
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default = "yes")]
    pub live: bool,
    #[serde(default = "yes")]
    pub premiere: bool,
    #[serde(default = "yes")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub interval_sec: u64,
    pub popup_seconds: u64,
    pub sound: bool,
    /// "system" | "dark" | "light"
    pub theme: String,
    pub launch_at_startup: bool,
    pub auto_open: bool,
    pub alert_scheduled: bool,
    pub mark_hotkey: String,
    pub onboarded: bool,
    /// 알림 일시정지 (확인은 계속하고 팝업만 안 띄움)
    pub paused: bool,
    /// 게임·전체화면 중에는 팝업을 미뤘다가 끝나면 띄우기
    pub defer_fullscreen: bool,
    /// 방송을 앱 안 플레이어 창에서 열기 (끄면 기본 브라우저)
    pub open_in_app: bool,
    /// 바깥 브라우저: "default" | "chrome" | "edge"
    pub browser: String,
    pub channels: Vec<ChannelCfg>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            interval_sec: 60,
            popup_seconds: 20,
            sound: true,
            theme: "system".into(),
            launch_at_startup: true,
            auto_open: false,
            alert_scheduled: true,
            mark_hotkey: "Ctrl+Shift+M".into(),
            onboarded: false,
            paused: false,
            defer_fullscreen: true,
            open_in_app: true,
            browser: "default".into(),
            channels: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ChannelCache {
    pub id: Option<String>,
    pub name: Option<String>,
    pub avatar: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PendingStatus {
    Scheduled,
    Playing,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Pending {
    pub handle: String,
    pub title: String,
    pub start: Option<DateTime<Utc>>,
    pub status: PendingStatus,
    pub last_check: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AlertKind {
    Live,
    PremiereStart,
    PremiereScheduled,
    Test,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AlertEvent {
    pub id: String,
    pub kind: AlertKind,
    pub handle: String,
    pub channel: String,
    pub title: String,
    pub video_id: String,
    pub url: String,
    pub thumb: String,
    pub at: DateTime<Utc>,
    pub start: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Mark {
    pub id: String,
    pub at: DateTime<Utc>,
    pub handle: String,
    pub channel: String,
    pub title: String,
    pub video_id: String,
    /// 방송 시작부터 몇 초 지점인지
    pub offset_sec: Option<i64>,
    #[serde(default)]
    pub note: String,
}

impl Mark {
    pub fn url(&self) -> String {
        match self.offset_sec {
            Some(s) => format!("https://www.youtube.com/watch?v={}&t={}s", self.video_id, s.max(0)),
            None => format!("https://www.youtube.com/watch?v={}", self.video_id),
        }
    }
}

/// 디스크에 저장되는 상태
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    pub channels: BTreeMap<String, ChannelCache>,
    pub alerted: BTreeMap<String, DateTime<Utc>>,
    pub seen: BTreeMap<String, String>,
    pub pending: BTreeMap<String, Pending>,
    pub history: Vec<AlertEvent>,
    pub marks: Vec<Mark>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChannelStatus {
    /// 아직 한 번도 확인 안 함
    Waiting,
    Idle,
    Live,
    Premiere,
    /// 연속으로 확인에 실패
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OnAir {
    pub video_id: String,
    pub title: String,
    pub url: String,
    pub thumb: String,
    pub started_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChannelView {
    pub handle: String,
    pub name: String,
    pub avatar: Option<String>,
    pub enabled: bool,
    pub live: bool,
    pub premiere: bool,
    pub status: ChannelStatus,
    pub on_air: Option<OnAir>,
    pub last_checked: Option<DateTime<Utc>>,
    pub last_live: Option<DateTime<Utc>>,
    pub error: Option<String>,
    pub failures: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpcomingView {
    pub video_id: String,
    pub handle: String,
    pub channel: String,
    pub title: String,
    pub url: String,
    pub thumb: String,
    pub start: Option<DateTime<Utc>>,
    pub playing: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub channels: Vec<ChannelView>,
    pub upcoming: Vec<UpcomingView>,
    pub history: Vec<AlertEvent>,
    pub marks: Vec<MarkView>,
    pub settings: Settings,
    pub last_run: Option<DateTime<Utc>>,
    pub next_run: Option<DateTime<Utc>>,
    pub checking: bool,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MarkView {
    #[serde(flatten)]
    pub mark: Mark,
    pub url: String,
    pub thumb: String,
}

pub fn thumb(video_id: &str) -> String {
    format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")
}

pub fn watch_url(video_id: &str) -> String {
    format!("https://www.youtube.com/watch?v={video_id}")
}
