mod store;
mod tray;
mod popup;
mod update;
mod viewer;
mod browser;

use chrono::Utc;
use onscene_core::{fetch::HttpFetcher, model::*, Engine};
use rand::Rng;
use serde::Deserialize;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State as TState, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tokio::sync::Notify;

pub struct Shared {
    pub engine: Mutex<Engine>,
    pub wake: Notify,
    pub checking: Mutex<bool>,
    pub next_run: Mutex<Option<chrono::DateTime<Utc>>>,
    pub paths: store::Paths,
    /// 전체화면이라 미뤄둔 알림
    pub deferred: Mutex<Vec<AlertEvent>>,
}

type S<'a> = TState<'a, Arc<Shared>>;

pub fn snapshot(app: &AppHandle) -> Snapshot {
    let sh = app.state::<Arc<Shared>>();
    let e = sh.engine.lock().unwrap();
    let mut s = e.snapshot(*sh.next_run.lock().unwrap(), *sh.checking.lock().unwrap(), &app.package_info().version.to_string());
    s.settings = e.settings.clone();
    s
}

fn broadcast(app: &AppHandle) {
    let s = snapshot(app);
    tray::refresh(app, &s);
    let _ = app.emit("snapshot", &s);
}

fn persist(app: &AppHandle) {
    let sh = app.state::<Arc<Shared>>();
    let e = sh.engine.lock().unwrap();
    store::save(&sh.paths, &e.settings, &e.state);
}

/// 설정이 바뀌거나 상태가 바뀐 뒤 공통 처리
fn changed(app: &AppHandle) {
    persist(app);
    broadcast(app);
}

#[tauri::command]
fn get_snapshot(app: AppHandle) -> Snapshot {
    snapshot(&app)
}

#[tauri::command]
fn add_channel(app: AppHandle, sh: S, input: String) -> Result<String, String> {
    let h = sh.engine.lock().unwrap().add_channel(&input)?;
    changed(&app);
    sh.wake.notify_one();
    Ok(h)
}

#[tauri::command]
fn remove_channel(app: AppHandle, sh: S, handle: String) {
    sh.engine.lock().unwrap().remove_channel(&handle);
    changed(&app);
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChannelPatch {
    name: Option<String>,
    live: Option<bool>,
    premiere: Option<bool>,
    enabled: Option<bool>,
}

#[tauri::command]
fn update_channel(app: AppHandle, sh: S, handle: String, patch: ChannelPatch) {
    {
        let mut e = sh.engine.lock().unwrap();
        if let Some(c) = e.settings.channels.iter_mut().find(|c| c.handle == handle) {
            if let Some(n) = patch.name {
                c.name = Some(n.trim().to_string()).filter(|n| !n.is_empty());
            }
            if let Some(v) = patch.live {
                c.live = v;
            }
            if let Some(v) = patch.premiere {
                c.premiere = v;
            }
            if let Some(v) = patch.enabled {
                c.enabled = v;
            }
        }
    }
    changed(&app);
    sh.wake.notify_one();
}

#[tauri::command]
fn reorder_channels(app: AppHandle, sh: S, handles: Vec<String>) {
    {
        let mut e = sh.engine.lock().unwrap();
        e.settings.channels.sort_by_key(|c| handles.iter().position(|h| h == &c.handle).unwrap_or(usize::MAX));
    }
    changed(&app);
}

#[tauri::command]
fn save_settings(app: AppHandle, sh: S, settings: Settings) -> Result<(), String> {
    let (old_key, new_key, startup) = {
        let mut e = sh.engine.lock().unwrap();
        let old = e.settings.mark_hotkey.clone();
        e.set_settings(settings);
        (old, e.settings.mark_hotkey.clone(), e.settings.launch_at_startup)
    };
    apply_autostart(&app, startup);
    if old_key != new_key {
        if let Err(err) = register_hotkey(&app, &old_key, &new_key) {
            // 못 쓰는 단축키면 원래대로
            sh.engine.lock().unwrap().settings.mark_hotkey = old_key.clone();
            let _ = register_hotkey(&app, &new_key, &old_key);
            changed(&app);
            return Err(err);
        }
    }
    changed(&app);
    sh.wake.notify_one();
    Ok(())
}

#[tauri::command]
fn check_now(sh: S) {
    sh.wake.notify_one();
}

#[tauri::command]
fn add_mark(app: AppHandle, handle: Option<String>) -> Result<MarkView, String> {
    do_mark(&app, handle.as_deref())
}

fn do_mark(app: &AppHandle, handle: Option<&str>) -> Result<MarkView, String> {
    let sh = app.state::<Arc<Shared>>();
    let r = sh.engine.lock().unwrap().add_mark(Utc::now(), handle);
    match r {
        Ok(m) => {
            changed(app);
            let v = MarkView { url: m.url(), thumb: thumb(&m.video_id), mark: m };
            popup::toast(app, "mark", &v);
            Ok(v)
        }
        Err(e) => {
            popup::toast(app, "mark_fail", &e);
            Err(e)
        }
    }
}

#[tauri::command]
fn update_mark_note(app: AppHandle, sh: S, id: String, note: String) {
    sh.engine.lock().unwrap().update_mark_note(&id, &note);
    changed(&app);
}

#[tauri::command]
fn delete_mark(app: AppHandle, sh: S, id: String) {
    sh.engine.lock().unwrap().delete_mark(&id);
    changed(&app);
}

#[tauri::command]
fn clear_history(app: AppHandle, sh: S) {
    sh.engine.lock().unwrap().clear_history();
    changed(&app);
}

#[tauri::command]
fn test_alert(app: AppHandle, sh: S) {
    let ev = sh.engine.lock().unwrap().test_event(Utc::now());
    popup::alert(&app, &ev);
}

#[tauri::command]
fn show_main(app: AppHandle) {
    show_main_window(&app);
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    persist(&app);
    app.exit(0);
}

#[tauri::command]
fn legacy_status() -> bool {
    store::legacy_startup_file().map_or(false, |p| p.exists())
}

#[tauri::command]
fn disable_legacy() -> Result<(), String> {
    match store::legacy_startup_file() {
        Some(p) if p.exists() => std::fs::remove_file(p).map_err(|e| e.to_string()),
        _ => Ok(()),
    }
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn apply_autostart(app: &AppHandle, on: bool) {
    let a = app.autolaunch();
    let enabled = a.is_enabled().unwrap_or(false);
    if on && !enabled {
        let _ = a.enable();
    } else if !on && enabled {
        let _ = a.disable();
    }
}

fn register_hotkey(app: &AppHandle, old: &str, new: &str) -> Result<(), String> {
    let gs = app.global_shortcut();
    if !old.is_empty() {
        let _ = gs.unregister(old);
    }
    if new.is_empty() {
        return Ok(());
    }
    gs.on_shortcut(new, |app, _sc, ev| {
        if ev.state == ShortcutState::Pressed {
            let _ = do_mark(app, None);
        }
    })
    .map_err(|e| format!("이 단축키는 쓸 수 없어요 ({e})"))
}

/// 감시 루프: 설정한 간격마다 확인하고, 새 알림을 팝업으로 보내요.
fn spawn_checker(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let fetcher = HttpFetcher::new();
        let sh = app.state::<Arc<Shared>>().inner().clone();
        let mut logged: std::collections::HashMap<String, String> = Default::default();
        loop {
            *sh.checking.lock().unwrap() = true;
            broadcast(&app);
            let mut work = sh.engine.lock().unwrap().clone();
            let alerts = work.tick(&fetcher, Utc::now()).await;
            // 확인 실패를 기록 파일에 남겨요 (같은 내용은 한 번만)
            let mut now_errs: Vec<(String, String)> = work.soft_errors.clone();
            now_errs.extend(work.runtime.iter().filter_map(|(h, r)| r.error.clone().map(|e| (h.clone(), e))));
            for (h, e) in &now_errs {
                if logged.get(h) != Some(e) {
                    browser::log(&app, &format!("{h} 확인 실패: {e}"));
                }
            }
            logged = now_errs.into_iter().collect();
            let (interval, auto_open, paused) = {
                let mut e = sh.engine.lock().unwrap();
                e.merge_tick(work);
                (e.settings.interval_sec, e.settings.auto_open, e.settings.paused)
            };
            // 같은 순간에 모두가 요청하지 않도록 ±10% 흔들기
            let jitter = rand::thread_rng().gen_range(0.9..1.1);
            let wait = Duration::from_secs_f64(interval as f64 * jitter);
            *sh.next_run.lock().unwrap() = Some(Utc::now() + chrono::Duration::from_std(wait).unwrap());
            *sh.checking.lock().unwrap() = false;
            persist(&app);
            broadcast(&app);
            for ev in alerts.iter().filter(|_| !paused) {
                popup::alert(&app, ev);
                if auto_open && matches!(ev.kind, AlertKind::Live | AlertKind::PremiereStart) {
                    let _ = viewer::open_video(&app, &ev.url);
                }
            }
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = sh.wake.notified() => {}
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let hidden = std::env::args().any(|a| a == "--hidden");
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main_window(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            let paths = store::Paths::new(app.handle())?;
            let (settings, state) = store::load(&paths);
            let startup = settings.launch_at_startup;
            let hotkey = settings.mark_hotkey.clone();
            let onboarded = settings.onboarded;
            app.manage(Arc::new(Shared {
                engine: Mutex::new(Engine::new(settings, state)),
                wake: Notify::new(),
                checking: Mutex::new(false),
                next_run: Mutex::new(None),
                paths,
                deferred: Mutex::new(vec![]),
            }));
            let h = app.handle().clone();
            tray::create(&h)?;
            popup::create(&h)?;
            apply_autostart(&h, startup);
            let _ = register_hotkey(&h, "", &hotkey);
            if !hidden || !onboarded {
                show_main_window(&h);
            }
            popup::spawn_deferred_watch(h.clone());
            update::spawn_watch(h.clone());
            spawn_checker(h);
            Ok(())
        })
        .on_window_event(|w, ev| {
            // 메인 창의 X는 종료가 아니라 트레이로 숨기기
            if let WindowEvent::CloseRequested { api, .. } = ev {
                if w.label() == "main" {
                    api.prevent_close();
                    let _ = w.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            add_channel,
            remove_channel,
            update_channel,
            reorder_channels,
            save_settings,
            check_now,
            add_mark,
            update_mark_note,
            delete_mark,
            clear_history,
            test_alert,
            show_main,
            quit_app,
            legacy_status,
            disable_legacy,
            popup::popup_layout,
            popup::popup_hide,
            popup::popup_open,
            update::check_update,
            viewer::open_video_cmd,
            viewer::player_bounds,
            viewer::player_close,
            viewer::player_url,
            browser::open_log_folder,
            browser::browsers_installed,
            update::install_update,
        ])
        .run(tauri::generate_context!())
        .expect("ON SCENE 실행 실패");
}
