use std::sync::Mutex;
use std::time::{Duration, Instant};

use floating_core::server::{now_millis, CoreServer, ServerCommand, ServerHandle};
use floating_core::{DecisionRequest, UiCommand};
use floating_protocol::IslandSnapshot;
use serde::Serialize;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, State, Wry};

mod autostart;
mod tray;
mod window_layer;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReminderStatus {
    paused: bool,
    remaining_secs: u64,
    tray_state: &'static str,
    autostart: bool,
}

struct AppState {
    server: ServerHandle,
    paused_until: Mutex<Option<Instant>>,
    tray: Mutex<Option<TrayIcon>>,
    autostart_item: Mutex<Option<CheckMenuItem<Wry>>>,
    last_state: Mutex<tray::TrayState>,
}

impl AppState {
    fn is_paused(&self) -> bool {
        self.paused_until.lock().expect("pause mutex").is_some()
    }
}

async fn refresh_tray(state: &AppState, snapshot: Option<IslandSnapshot>) {
    let snapshot = match snapshot {
        Some(snapshot) => snapshot,
        None => state.server.snapshot().await,
    };
    let next = tray::tray_state(&snapshot, state.is_paused());
    *state.last_state.lock().expect("tray state mutex") = next;
    if let Some(tray) = state.tray.lock().expect("tray mutex").as_ref() {
        if let Err(error) = tray.set_icon(Some(next.icon())) {
            eprintln!("floating-desktop: tray icon update failed: {error}");
        }
    }
}

async fn set_paused(state: &AppState, minutes: Option<u32>) -> Result<(), String> {
    match minutes {
        Some(minutes) if minutes > 0 => {
            *state.paused_until.lock().expect("pause mutex") =
                Some(Instant::now() + Duration::from_secs(minutes as u64 * 60));
            send_ui(state, UiCommand::Suppress(true)).await?;
            eprintln!("floating-desktop: reminders paused minutes={minutes}");
        }
        _ => {
            *state.paused_until.lock().expect("pause mutex") = None;
            send_ui(state, UiCommand::Suppress(false)).await?;
            eprintln!("floating-desktop: reminders resumed");
        }
    }
    refresh_tray(state, None).await;
    Ok(())
}

#[tauri::command]
async fn get_snapshot(state: State<'_, AppState>) -> Result<IslandSnapshot, String> {
    Ok(state.server.snapshot().await)
}

#[tauri::command(rename_all = "camelCase")]
async fn decide(
    event_id: String,
    action_id: String,
    confirmed_high_risk: bool,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .server
        .send(ServerCommand::Decide(DecisionRequest {
            event_id,
            action_id,
            confirmed_high_risk,
        }))
        .await
}

async fn send_ui(state: &AppState, command: UiCommand) -> Result<(), String> {
    state.server.send(ServerCommand::Ui(command)).await
}

#[tauri::command]
async fn hover(state: State<'_, AppState>) -> Result<(), String> {
    send_ui(&state, UiCommand::Peek).await
}

#[tauri::command]
async fn leave(state: State<'_, AppState>) -> Result<(), String> {
    send_ui(&state, UiCommand::EndPeek).await
}

#[tauri::command]
async fn expand(state: State<'_, AppState>) -> Result<(), String> {
    send_ui(&state, UiCommand::Expand).await
}

#[tauri::command]
async fn collapse(state: State<'_, AppState>) -> Result<(), String> {
    send_ui(&state, UiCommand::Collapse).await
}

#[tauri::command]
async fn suppress(suppressed: bool, state: State<'_, AppState>) -> Result<(), String> {
    send_ui(&state, UiCommand::Suppress(suppressed)).await
}

#[tauri::command]
async fn pause_reminders(minutes: u32, state: State<'_, AppState>) -> Result<(), String> {
    set_paused(&state, Some(minutes)).await
}

#[tauri::command]
async fn resume_reminders(state: State<'_, AppState>) -> Result<(), String> {
    set_paused(&state, None).await
}

#[tauri::command]
fn reminder_status(state: State<'_, AppState>) -> Result<ReminderStatus, String> {
    let guard = state.paused_until.lock().expect("pause mutex");
    let remaining_secs = guard
        .as_ref()
        .map(|until| until.saturating_duration_since(Instant::now()).as_secs())
        .unwrap_or(0);
    let autostart = state
        .autostart_item
        .lock()
        .expect("autostart mutex")
        .as_ref()
        .and_then(|item| item.is_checked().ok())
        .unwrap_or(false);
    Ok(ReminderStatus {
        paused: guard.is_some(),
        remaining_secs,
        tray_state: state.last_state.lock().expect("tray state mutex").label(),
        autostart,
    })
}

#[tauri::command]
fn autostart_status() -> Result<Vec<String>, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    Ok(autostart::status(&exe)?.lines())
}

#[tauri::command]
fn autostart_enable() -> Result<Vec<String>, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    Ok(autostart::enable(&exe)?.lines)
}

#[tauri::command]
fn autostart_disable() -> Result<Vec<String>, String> {
    Ok(autostart::disable()?.lines)
}

#[tauri::command]
fn open_source(source: String) -> Result<(), String> {
    let result = match source.as_str() {
        "amp" => activate("Amp"),
        "pi" => activate("Pi"),
        "browser" => std::process::Command::new(if cfg!(windows) { "cmd" } else { "xdg-open" })
            .args(if cfg!(windows) {
                vec!["/C", "start", "", "about:blank"]
            } else {
                vec!["about:blank"]
            })
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string()),
        _ => Ok(()),
    };
    result
}

#[cfg(target_os = "macos")]
fn activate(name: &str) -> Result<(), String> {
    std::process::Command::new("open")
        .args(["-a", name])
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "windows")]
fn activate(name: &str) -> Result<(), String> {
    std::process::Command::new("cmd")
        .args(["/C", "start", "", name])
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn activate(_name: &str) -> Result<(), String> {
    Ok(())
}

fn toggle_island(app: &tauri::AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    #[cfg(target_os = "macos")]
    {
        let _ = &window;
        let _ = window_layer::set_panel_visible(!window_layer::panel_is_visible());
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = if window.is_visible().unwrap_or(false) { window.hide() } else { window.show() };
    }
}

fn log_action(prefix: &str, lines: Vec<String>) {
    for line in lines {
        eprintln!("floating-desktop: {prefix} {line}");
    }
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let server = CoreServer::new(now_millis());
            let handle = server.handle();
            app.manage(AppState {
                server: handle.clone(),
                paused_until: Mutex::new(None),
                tray: Mutex::new(None),
                autostart_item: Mutex::new(None),
                last_state: Mutex::new(tray::TrayState::Idle),
            });

            let island = app.get_webview_window("main").expect("main window");
            window_layer::apply_initial(&island).map_err(std::io::Error::other)?;

            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) = server.run().await {
                    eprintln!("floating-desktop: core server stopped: {error}");
                }
            });

            let timer_handle = app_handle.clone();
            let mut snapshots = handle.subscribe();
            let app_handle = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                while let Ok(snapshot) = snapshots.recv().await {
                    let _ = app_handle.emit("snapshot", snapshot.clone());
                    refresh_tray(&app_handle.state::<AppState>(), Some(snapshot)).await;
                }
            });

            let mut layout_snapshots = handle.subscribe();
            let layout_window = island.clone();
            tauri::async_runtime::spawn(async move {
                let mut last_blocking = false;
                while let Ok(snapshot) = layout_snapshots.recv().await {
                    let blocking = snapshot.active.is_some();
                    if blocking != last_blocking {
                        if let Err(error) = window_layer::apply_layout(&layout_window, blocking) {
                            eprintln!("floating-desktop: layout update failed: {error}");
                        }
                        last_blocking = blocking;
                    }
                }
            });

            tauri::async_runtime::spawn(async move {
                let mut ticker = tokio::time::interval(Duration::from_secs(1));
                loop {
                    ticker.tick().await;
                    let state = timer_handle.state::<AppState>();
                    let expired = {
                        let mut guard = state.paused_until.lock().expect("pause mutex");
                        if guard.is_some_and(|until| Instant::now() >= until) {
                            *guard = None;
                            true
                        } else {
                            false
                        }
                    };
                    if expired {
                        if let Err(error) = state.server.send(ServerCommand::Ui(UiCommand::Suppress(false))).await {
                            eprintln!("floating-desktop: resume after pause failed: {error}");
                        }
                        refresh_tray(&state, None).await;
                    }
                }
            });

            let show = MenuItem::with_id(app, tray::ID_SHOW, tray::LABEL_SHOW, true, None::<&str>)?;
            let pause_5 = MenuItem::with_id(app, tray::pause_id(5), tray::pause_label(5), true, None::<&str>)?;
            let pause_15 = MenuItem::with_id(app, tray::pause_id(15), tray::pause_label(15), true, None::<&str>)?;
            let pause_30 = MenuItem::with_id(app, tray::pause_id(30), tray::pause_label(30), true, None::<&str>)?;
            let pause_60 = MenuItem::with_id(app, tray::pause_id(60), tray::pause_label(60), true, None::<&str>)?;
            let pause = Submenu::with_id_and_items(
                app,
                "pause",
                tray::LABEL_PAUSE,
                true,
                &[&pause_5, &pause_15, &pause_30, &pause_60],
            )?;
            let resume = MenuItem::with_id(app, tray::ID_RESUME, tray::LABEL_RESUME, true, None::<&str>)?;
            let exe = std::env::current_exe().map_err(std::io::Error::other)?;
            let autostart_on = autostart::status(&exe).map_err(|error| std::io::Error::other(error))?.matches;
            let autostart = CheckMenuItem::with_id(
                app,
                tray::ID_AUTOSTART,
                tray::LABEL_AUTOSTART,
                true,
                autostart_on,
                None::<&str>,
            )?;
            let quit = MenuItem::with_id(app, tray::ID_QUIT, tray::LABEL_QUIT, true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &pause, &resume, &autostart, &quit])?;
            let icon = tray::TrayState::Idle.icon();
            let tray_icon = TrayIconBuilder::with_id("floating")
                .menu(&menu)
                .icon(icon)
                .title("Floating 信息岛")
                .tooltip("Floating 信息岛")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    tray::ID_QUIT => app.exit(0),
                    tray::ID_SHOW => toggle_island(app),
                    tray::ID_RESUME => {
                        let app_handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            if let Err(error) = set_paused(&app_handle.state::<AppState>(), None).await {
                                eprintln!("floating-desktop: resume failed: {error}");
                            }
                        });
                    }
                    tray::ID_AUTOSTART => {
                        let state = app.state::<AppState>();
                        let checked = state
                            .autostart_item
                            .lock()
                            .expect("autostart mutex")
                            .as_ref()
                            .and_then(|item| item.is_checked().ok())
                            .unwrap_or(false);
                        let exe = match std::env::current_exe() {
                            Ok(exe) => exe,
                            Err(error) => {
                                eprintln!("floating-desktop: autostart exe lookup failed: {error}");
                                return;
                            }
                        };
                        let result = if checked { autostart::disable() } else { autostart::enable(&exe) };
                        match result {
                            Ok(action) => {
                                log_action("autostart", action.lines);
                                if let Some(item) = state.autostart_item.lock().expect("autostart mutex").as_ref() {
                                    let _ = item.set_checked(!checked);
                                }
                            }
                            Err(error) => eprintln!("floating-desktop: autostart toggle failed: {error}"),
                        }
                    }
                    id if id.starts_with("pause_") => {
                        let minutes = id.strip_prefix("pause_").and_then(|value| value.parse::<u32>().ok());
                        let app_handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            if let Some(minutes) = minutes {
                                if let Err(error) = set_paused(&app_handle.state::<AppState>(), Some(minutes)).await {
                                    eprintln!("floating-desktop: pause failed: {error}");
                                }
                            }
                        });
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        toggle_island(tray.app_handle());
                    }
                })
                .build(app)?;
            app.state::<AppState>().tray.lock().expect("tray mutex").replace(tray_icon.clone());
            app.state::<AppState>()
                .autostart_item
                .lock()
                .expect("autostart mutex")
                .replace(autostart.clone());
            let refresh_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                refresh_tray(&refresh_handle.state::<AppState>(), None).await;
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            decide,
            hover,
            leave,
            expand,
            collapse,
            suppress,
            pause_reminders,
            resume_reminders,
            reminder_status,
            autostart_status,
            autostart_enable,
            autostart_disable,
            open_source,
            window_layer::set_click_through
        ])
        .run(tauri::generate_context!())
        .expect("error while running Floating");
}
