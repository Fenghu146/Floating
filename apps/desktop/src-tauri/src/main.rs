use floating_core::server::{now_millis, CoreServer, ServerCommand, ServerHandle};
use floating_core::{DecisionRequest, UiCommand};
use floating_protocol::IslandSnapshot;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, State};

mod window_layer;

struct AppState {
    server: ServerHandle,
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

async fn send_ui(state: &State<'_, AppState>, command: UiCommand) -> Result<(), String> {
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

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let server = CoreServer::new(now_millis());
            let handle = server.handle();
            app.manage(AppState { server: handle.clone() });

            let island = app.get_webview_window("main").expect("main window");
            window_layer::apply_initial(&island).map_err(std::io::Error::other)?;
            #[cfg(target_os = "macos")]
            window_layer::start_pointer_tap();

            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) = server.run().await {
                    eprintln!("floating-desktop: core server stopped: {error}");
                }
            });

            let mut snapshots = handle.subscribe();
            let app_handle = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                while let Ok(snapshot) = snapshots.recv().await {
                    let _ = app_handle.emit("snapshot", snapshot);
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

            let show = MenuItem::with_id(app, "show", "显示 / 隐藏", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            #[cfg(target_os = "macos")]
            let permission = MenuItem::with_id(
                app,
                "permission",
                if window_layer::tap_permission_ok() {
                    "输入监视：已授权"
                } else {
                    "缺少输入监视权限：岛暂不可点击"
                },
                false,
                None::<&str>,
            )?;
            #[cfg(target_os = "macos")]
            let menu = Menu::with_items(app, &[&permission, &show, &quit])?;
            #[cfg(not(target_os = "macos"))]
            let menu = Menu::with_items(app, &[&show, &quit])?;
            let icon = app.default_window_icon().cloned();
            let mut builder = TrayIconBuilder::new().menu(&menu).show_menu_on_left_click(false);
            if let Some(icon) = icon {
                builder = builder.icon(icon);
            }
            builder
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "quit" => app.exit(0),
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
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
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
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
                    }
                })
                .build(app)?;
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
            open_source,
            window_layer::set_click_through
        ])
        .run(tauri::generate_context!())
        .expect("error while running Floating");
}
