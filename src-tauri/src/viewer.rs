//! 메인 창 안의 플레이어. 메인 창 위에 유튜브 페이지를 담은 웹뷰를 하나 더 얹어서,
//! 화면(ui)이 비워둔 자리(플레이어 탭)에 맞춰 크기와 위치를 맞춰요.
//! 유튜브 페이지를 그대로 쓰니까 실시간 채팅과 댓글도 유튜브와 똑같이 쓸 수 있어요.
//! 이 웹뷰에는 앱 기능 권한을 주지 않아요 (capabilities에 없는 라벨).

use crate::{browser, show_main_window, Shared};
use std::sync::Arc;
use tauri::{webview::NewWindowResponse, AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Url, WebviewBuilder, WebviewUrl};

const LABEL: &str = "player";

/// 유튜브·구글 로그인 페이지만 플레이어 안에서 열고, 나머지는 바깥 브라우저로 보내요.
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

/// 플레이어 웹뷰에 주소를 띄우고, 메인 창을 열어 플레이어 탭으로 보내요.
pub fn open(app: &AppHandle, url: &str) -> Result<(), String> {
    let u: Url = url.parse().map_err(|_| "주소가 올바르지 않아요".to_string())?;
    if let Some(w) = app.get_webview(LABEL) {
        w.navigate(u).map_err(|e| e.to_string())?;
    } else {
        let win = app.get_window("main").ok_or("메인 창을 찾지 못했어요")?;
        let (a1, a2) = (app.clone(), app.clone());
        let builder = WebviewBuilder::new(LABEL, WebviewUrl::External(u))
            .on_navigation(move |url| {
                if allowed(url) {
                    return true;
                }
                let _ = browser::open_external(&a1, url.as_str());
                false
            })
            .on_new_window(move |url, _| {
                if !allowed(&url) {
                    let _ = browser::open_external(&a2, url.as_str());
                }
                NewWindowResponse::Deny
            });
        // 처음엔 숨겨두고, 화면이 자리를 알려주면 그 자리에 보여줘요
        let wv = win.add_child(builder, LogicalPosition::new(0.0, 0.0), LogicalSize::new(1.0, 1.0)).map_err(|e| e.to_string())?;
        let _ = wv.hide();
    }
    show_main_window(app);
    let _ = app.emit_to("main", "player-open", url);
    Ok(())
}

/// 설정에 따라 앱 안 플레이어 또는 바깥 브라우저로 열어요.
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

/// 창이나 웹뷰를 만들고 움직이는 명령은 반드시 async여야 해요.
/// 윈도우에서 동기 명령 안에서 만들면 메인 스레드가 멈춰서 흰 화면으로 굳어요.
#[tauri::command]
pub async fn open_video_cmd(app: AppHandle, url: String, external: Option<bool>) -> Result<(), String> {
    if !is_youtube(&url) {
        return Err("유튜브 주소만 열 수 있어요".into());
    }
    if external.unwrap_or(false) {
        return browser::open_external(&app, &url);
    }
    open_video(&app, &url)
}

/// 화면이 비워둔 플레이어 자리(논리 px). 크기가 0이면 숨겨요.
#[tauri::command]
pub async fn player_bounds(app: AppHandle, x: f64, y: f64, w: f64, h: f64) -> Result<(), String> {
    let Some(wv) = app.get_webview(LABEL) else { return Ok(()) };
    if w < 2.0 || h < 2.0 {
        return wv.hide().map_err(|e| e.to_string());
    }
    wv.set_position(LogicalPosition::new(x, y)).map_err(|e| e.to_string())?;
    wv.set_size(LogicalSize::new(w, h)).map_err(|e| e.to_string())?;
    wv.show().map_err(|e| e.to_string())
}

/// 플레이어 닫기: 숨기고 빈 페이지로 바꿔 소리를 멈춰요.
#[tauri::command]
pub async fn player_close(app: AppHandle) -> Result<(), String> {
    if let Some(wv) = app.get_webview(LABEL) {
        let _ = wv.hide();
        let _ = wv.navigate("about:blank".parse().unwrap());
    }
    Ok(())
}

/// 플레이어가 지금 보고 있는 주소 (브라우저로 옮겨 열기용)
#[tauri::command]
pub async fn player_url(app: AppHandle) -> Option<String> {
    app.get_webview(LABEL).and_then(|w| w.url().ok()).map(|u| u.to_string()).filter(|u| u.starts_with("https://"))
}
