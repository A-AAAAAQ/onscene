//! 바깥 브라우저로 열기. 설정에서 고른 브라우저(크롬, 엣지)가 있으면 그걸로,
//! 없거나 "기본 브라우저"면 윈도우 기본 브라우저로 열어요.
//! 문제가 생기면 onscene.log에 남기고 화면에도 알려요.

use crate::Shared;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

fn candidates(which: &str) -> Vec<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let mut roots = vec![];
    for k in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Some(r) = env(k) {
            roots.push(r);
        }
    }
    let rel = match which {
        "chrome" => r"Google\Chrome\Application\chrome.exe",
        "edge" => r"Microsoft\Edge\Application\msedge.exe",
        _ => return vec![],
    };
    roots.into_iter().map(|r| r.join(rel)).collect()
}

/// 이 컴퓨터에 그 브라우저가 깔려 있는지
pub fn installed(which: &str) -> bool {
    candidates(which).iter().any(|p| p.exists())
}

pub fn open_external(app: &AppHandle, url: &str) -> Result<(), String> {
    let which = app.state::<Arc<Shared>>().engine.lock().unwrap().settings.browser.clone();
    if let Some(exe) = candidates(&which).into_iter().find(|p| p.exists()) {
        let mut cmd = std::process::Command::new(&exe);
        cmd.arg(url);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // 콘솔 창 안 띄우기
        }
        match cmd.spawn() {
            Ok(_) => return Ok(()),
            Err(e) => log(app, &format!("{} 실행 실패: {e}", exe.display())),
        }
    }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// 오류 기록. 설정 > 정보에서 폴더를 열 수 있어요.
pub fn log(app: &AppHandle, msg: &str) {
    let Ok(dir) = app.path().app_local_data_dir() else { return };
    let path = dir.join("onscene.log");
    // 너무 커지면 새로 시작
    if std::fs::metadata(&path).map_or(false, |m| m.len() > 512 * 1024) {
        let _ = std::fs::rename(&path, dir.join("onscene.old.log"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{} v{} {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), app.package_info().version, msg);
    }
}

/// 사용자에게 보여줄 안내 (메인 창 토스트, 알림 창)
pub fn notice(app: &AppHandle, msg: &str) {
    let _ = app.emit("notice", msg);
}

#[tauri::command]
pub fn open_log_folder(app: AppHandle) -> Result<(), String> {
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    let log = dir.join("onscene.log");
    if !log.exists() {
        let _ = std::fs::write(&log, "");
    }
    tauri_plugin_opener::reveal_item_in_dir(log).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn browsers_installed() -> Vec<String> {
    ["chrome", "edge"].iter().filter(|b| installed(b)).map(|b| b.to_string()).collect()
}
