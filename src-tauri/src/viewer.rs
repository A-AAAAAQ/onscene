//! 앱 안에서 유튜브를 보는 창. 유튜브 페이지를 그대로 열어서
//! 실시간 채팅과 댓글도 유튜브 그대로 쓸 수 있어요 (로그인은 이 창에서 한 번).
//! 이 창에는 앱 기능 권한을 주지 않아요 (capabilities에 없는 창).

use crate::{browser, Shared};
use std::sync::Arc;
use tauri::{webview::NewWindowResponse, AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder};

const LABEL: &str = "viewer";

/// 유튜브·구글 로그인 페이지만 이 창에서 열고, 나머지는 기본 브라우저로 보내요.
fn allowed(url: &Url) -> bool {
    if url.scheme() == "about" || url.scheme() == "data" || url.scheme() == "blob" {
        return true;
    }
    if url.scheme() != "https" {
        return false;
    }
    let host = url.host_str().unwrap_or("");
    let ends = |d: &str| host == d || host.ends_with(&format!(".{d}"));
    ends("youtube.com") || ends("youtu.be") || ends("google.com") || ends("gstatic.com") || ends("googleusercontent.com") || ends("ytimg.com")
}

pub fn is_youtube(url: &str) -> bool {
    Url::parse(url).ok().map_or(false, |u| {
        let h = u.host_str().unwrap_or("");
        u.scheme() == "https" && (h == "youtube.com" || h.ends_with(".youtube.com") || h == "youtu.be")
    })
}

pub fn open(app: &AppHandle, url: &str) -> Result<(), String> {
    let u: Url = url.parse().map_err(|_| "주소가 올바르지 않아요".to_string())?;
    if let Some(w) = app.get_webview_window(LABEL) {
        w.navigate(u).map_err(|e| e.to_string())?;
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }
    let (a1, a2) = (app.clone(), app.clone());
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::External(u))
        .title("ON SCENE 플레이어")
        .inner_size(1280.0, 760.0)
        .min_inner_size(640.0, 400.0)
        .center()
        .on_navigation(move |url| {
            if allowed(url) {
                return true;
            }
            let _ = browser::open_external(&a1, url.as_str());
            false
        })
        .on_new_window(move |url, _| {
            // 새 창으로 열리는 링크는 유튜브면 이 창에서, 아니면 브라우저로
            if !allowed(&url) {
                let _ = browser::open_external(&a2, url.as_str());
            }
            NewWindowResponse::Deny
        })
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// 설정에 따라 앱 안 플레이어 또는 기본 브라우저로 열어요.
pub fn open_video(app: &AppHandle, url: &str) -> Result<(), String> {
    if !is_youtube(url) {
        return Err("유튜브 주소만 열 수 있어요".into());
    }
    let in_app = app.state::<Arc<Shared>>().engine.lock().unwrap().settings.open_in_app;
    if in_app {
        // 앱 안 플레이어를 못 열면 이유를 남기고 브라우저로라도 열어요
        open(app, url).or_else(|e| {
            browser::log(app, &format!("앱 안 플레이어 열기 실패: {e}"));
            browser::notice(app, &format!("앱 안 플레이어를 열지 못해서 브라우저로 열었어요 ({e})"));
            browser::open_external(app, url)
        })
    } else {
        browser::open_external(app, url)
    }
}

/// async 명령이어야 해요 (popup_open 설명 참고)
#[tauri::command]
pub async fn open_video_cmd(app: AppHandle, url: String, external: Option<bool>) -> Result<(), String> {
    if external.unwrap_or(false) {
        if !is_youtube(&url) {
            return Err("유튜브 주소만 열 수 있어요".into());
        }
        return browser::open_external(&app, &url);
    }
    open_video(&app, &url)
}
