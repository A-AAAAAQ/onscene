//! 설정과 상태를 파일로 저장하고 불러와요.

use onscene_core::model::{ChannelCfg, Settings, State};
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

pub struct Paths {
    pub settings: PathBuf,
    pub state: PathBuf,
}

impl Paths {
    pub fn new(app: &AppHandle) -> Result<Self, Box<dyn std::error::Error>> {
        let dir = app.path().app_local_data_dir()?;
        fs::create_dir_all(&dir)?;
        Ok(Self { settings: dir.join("settings.json"), state: dir.join("state.json") })
    }
}

fn read_json<T: for<'de> Deserialize<'de>>(p: &Path) -> Option<T> {
    let text = fs::read_to_string(p).ok()?;
    match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
        Ok(v) => Some(v),
        Err(_) => {
            // 깨진 파일은 지우지 않고 옆에 남겨둬요
            let _ = fs::copy(p, p.with_extension("broken.json"));
            None
        }
    }
}

fn write_atomic(p: &Path, text: &str) {
    let tmp = p.with_extension("tmp");
    if fs::write(&tmp, text).is_ok() {
        let _ = fs::rename(&tmp, p);
    }
}

pub fn load(paths: &Paths) -> (Settings, State) {
    let settings = read_json(&paths.settings).unwrap_or_else(|| {
        let mut s = Settings::default();
        s.channels = legacy_channels();
        s
    });
    let state = read_json(&paths.state).unwrap_or_default();
    (settings, state)
}

pub fn save(paths: &Paths, settings: &Settings, state: &State) {
    if let Ok(t) = serde_json::to_string_pretty(settings) {
        write_atomic(&paths.settings, &t);
    }
    if let Ok(t) = serde_json::to_string(state) {
        write_atomic(&paths.state, &t);
    }
}

/// 예전 PowerShell 버전(v3)의 설치 폴더
fn legacy_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("ONSCENE"))
}

/// 예전 버전의 시작 프로그램 등록 파일
pub fn legacy_startup_file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join(r"Microsoft\Windows\Start Menu\Programs\Startup\ONSCENE.vbs"))
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct LegacyChannel {
    handle: String,
    name: Option<String>,
    live: Option<bool>,
    premiere: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct LegacySettings {
    #[serde(default)]
    channels: Vec<LegacyChannel>,
}

/// 처음 실행할 때 예전 버전에 등록한 채널을 그대로 가져와요.
fn legacy_channels() -> Vec<ChannelCfg> {
    let Some(dir) = legacy_dir() else { return vec![] };
    let Some(s) = read_json::<LegacySettings>(&dir.join("settings.json")) else { return vec![] };
    s.channels
        .into_iter()
        .filter(|c| c.handle.starts_with('@'))
        .map(|c| ChannelCfg {
            handle: c.handle,
            name: c.name,
            live: c.live.unwrap_or(true),
            premiere: c.premiere.unwrap_or(true),
            enabled: true,
        })
        .collect()
}
