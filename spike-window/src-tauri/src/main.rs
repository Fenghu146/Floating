#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Listener, Manager, PhysicalPosition, Position, WebviewWindow};

fn log_line(message: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../evidence/spike.log");
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let _ = writeln!(file, "{} {}", millis, message);
    }
}

#[cfg(windows)]
mod native {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, DefWindowProcW, EnumChildWindows, GetWindowLongPtrW, SetWindowLongPtrW,
    };

    const GWL_EXSTYLE: i32 = -20;
    const GWLP_WNDPROC: i32 = -4;
    const WM_NCHITTEST: u32 = 0x0084;
    const HTTRANSPARENT: isize = -1;
    pub const WS_EX_TRANSPARENT: isize = 0x0000_0020;
    pub const WS_EX_NOACTIVATE: isize = 0x0800_0000;
    pub const WS_EX_TOOLWINDOW: isize = 0x0000_0080;
    pub const WS_EX_LAYERED: isize = 0x0008_0000;
    pub const WS_EX_TOPMOST: isize = 0x0000_0008;

    static ORIGINALS: Mutex<Option<HashMap<isize, isize>>> = Mutex::new(None);
    pub static PASS_THROUGH: AtomicBool = AtomicBool::new(false);

    type WndProc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

    unsafe extern "system" fn subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_NCHITTEST && PASS_THROUGH.load(Ordering::SeqCst) {
            return HTTRANSPARENT;
        }
        let key = hwnd as isize;
        let original = {
            let guard = ORIGINALS.lock().unwrap();
            guard
                .as_ref()
                .and_then(|map| map.get(&key))
                .copied()
                .unwrap_or(0)
        };
        if original == 0 {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let proc: WndProc = std::mem::transmute(original);
        CallWindowProcW(Some(proc), hwnd, msg, wparam, lparam)
    }

    fn install_one(hwnd: HWND) {
        unsafe {
            let original = GetWindowLongPtrW(hwnd, GWLP_WNDPROC);
            if original == 0 {
                return;
            }
            let mut guard = ORIGINALS.lock().unwrap();
            let map = guard.get_or_insert_with(HashMap::new);
            if map.contains_key(&(hwnd as isize)) {
                return;
            }
            map.insert(hwnd as isize, original);
            drop(guard);
            SetWindowLongPtrW(hwnd, GWLP_WNDPROC, subclass_proc as *const () as isize);
        }
    }

    unsafe extern "system" fn enum_children(hwnd: HWND, _lparam: LPARAM) -> BOOL {
        install_one(hwnd);
        1
    }

    pub fn install_subclass(hwnd: isize) {
        install_one(hwnd as HWND);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            unsafe {
                EnumChildWindows(hwnd as HWND, Some(enum_children), 0);
            }
            let count = ORIGINALS
                .lock()
                .unwrap()
                .as_ref()
                .map(|map| map.len())
                .unwrap_or(0);
            super::log_line(&format!(
                "wndproc subclass installed on {} windows (root + descendants)",
                count
            ));
        });
    }

    pub fn style(hwnd: isize) -> isize {
        unsafe { GetWindowLongPtrW(hwnd as HWND, GWL_EXSTYLE) }
    }

    pub fn set_style(hwnd: isize, value: isize) -> isize {
        unsafe { SetWindowLongPtrW(hwnd as HWND, GWL_EXSTYLE, value) }
    }
}

fn report_style(label: &str, hwnd: isize) {
    #[cfg(windows)]
    {
        let s = native::style(hwnd);
        log_line(&format!(
            "{} hwnd=0x{:X} exstyle=0x{:X} transparent={} noactivate={} toolwindow={} layered={} topmost={}",
            label,
            hwnd,
            s,
            s & native::WS_EX_TRANSPARENT != 0,
            s & native::WS_EX_NOACTIVATE != 0,
            s & native::WS_EX_TOOLWINDOW != 0,
            s & native::WS_EX_LAYERED != 0,
            s & native::WS_EX_TOPMOST != 0
        ));
    }
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let window: WebviewWindow = app.get_webview_window("main").expect("main window");
            let hwnd = window.hwnd()?.0 as isize;
            log_line(&format!(
                "startup hwnd=0x{:X} scale_factor={}",
                hwnd,
                window.scale_factor()?
            ));
            report_style("startup", hwnd);

            #[cfg(windows)]
            {
                let before = native::style(hwnd);
                native::set_style(
                    hwnd,
                    before | native::WS_EX_NOACTIVATE | native::WS_EX_TOOLWINDOW,
                );
                report_style("after_noactivate", hwnd);
            }

            window.set_always_on_top(true)?;
            report_style("after_topmost", hwnd);

            #[cfg(windows)]
            {
                native::install_subclass(hwnd);
            }

            let toggle_window = window.clone();
            window.listen("spike-toggle", move |_event| {
                let hwnd = toggle_window.hwnd().expect("hwnd").0 as isize;
                let next = !native::PASS_THROUGH.load(std::sync::atomic::Ordering::SeqCst);
                let result = toggle_window.set_ignore_cursor_events(next);
                log_line(&format!(
                    "set_ignore_cursor_events({}) result={:?}",
                    next, result
                ));
                report_style(if next { "pass_on" } else { "pass_off" }, hwnd);
                native::PASS_THROUGH.store(next, std::sync::atomic::Ordering::SeqCst);
                let _ = toggle_window.emit("spike-state", if next { "on" } else { "off" });
            });

            let move_window = window.clone();
            window.listen("spike-move", move |event| {
                let payload = event.payload().trim_matches('"');
                let mut parts = payload.split(',');
                let x: i32 = parts
                    .next()
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(900);
                let y: i32 = parts
                    .next()
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(400);
                let _ = move_window.set_position(Position::Physical(PhysicalPosition::new(x, y)));
                log_line(&format!("move requested=({}, {})", x, y));
                if let Ok(rect) = move_window.outer_position() {
                    log_line(&format!("move actual={:?}", rect));
                }
            });

            window.listen("spike-click", |event| {
                log_line(&format!("button_click payload={}", event.payload()));
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
