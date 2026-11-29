use tauri::{PhysicalPosition, PhysicalSize, Position, Size, WebviewWindow};

const COLLAPSED_SIZE: (u32, u32) = (520, 112);
const BLOCKING_SIZE: (u32, u32) = (760, 520);
const TOP_MARGIN: i32 = 16;

#[cfg(windows)]
mod platform {
    use tauri::WebviewWindow;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, SetWindowLongPtrW};

    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_TRANSPARENT: isize = 0x0000_0020;
    const WS_EX_NOACTIVATE: isize = 0x0800_0000;
    const WS_EX_TOOLWINDOW: isize = 0x0000_0080;

    fn style(hwnd: isize) -> isize {
        unsafe { GetWindowLongPtrW(hwnd as HWND, GWL_EXSTYLE) }
    }

    fn set_style(hwnd: isize, value: isize) {
        unsafe {
            SetWindowLongPtrW(hwnd as HWND, GWL_EXSTYLE, value);
        }
    }

    /// Keep the island out of activation and the taskbar. Called again after
    /// Tauri changes window flags, because Tauri rewrites the whole ex-style.
    pub fn apply_noactivate(window: &WebviewWindow) {
        if let Ok(handle) = window.hwnd() {
            let hwnd = handle.0 as isize;
            let current = style(hwnd);
            set_style(
                hwnd,
                (current | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) & !WS_EX_TRANSPARENT,
            );
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    // Tauri owns an NSWindow, not an NSPanel. Until the shell is migrated to a
    // custom panel, keep the window non-key and on every Space via the ObjC
    // runtime. This is best-effort and must be verified on a real Mac.
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    use objc2_app_kit::NSApp;
    use tauri::WebviewWindow;

    pub fn apply_noactivate(window: &WebviewWindow) {
        if let Ok(handle) = window.ns_window() {
            let ns_window = handle as *mut AnyObject;
            unsafe {
                let _: () = msg_send![ns_window, setCanBecomeKey: false];
                let _: () = msg_send![ns_window, setCollectionBehavior: 1u64 << 1 | 1u64 << 4];
                let _: () = msg_send![ns_window, setLevel: 3i64];
            }
        }
        let _ = NSApp();
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod platform {
    use tauri::WebviewWindow;
    pub fn apply_noactivate(_window: &WebviewWindow) {}
}

pub fn apply_initial(window: &WebviewWindow) -> Result<(), String> {
    window
        .set_always_on_top(true)
        .map_err(|error| error.to_string())?;
    platform::apply_noactivate(window);
    apply_layout(window, false)
}

pub fn apply_layout(window: &WebviewWindow, blocking: bool) -> Result<(), String> {
    let (width, height) = if blocking {
        BLOCKING_SIZE
    } else {
        COLLAPSED_SIZE
    };
    window
        .set_size(Size::Physical(PhysicalSize::new(width, height)))
        .map_err(|error| error.to_string())?;

    if let Some(monitor) = window
        .current_monitor()
        .map_err(|error| error.to_string())?
    {
        let area = monitor.work_area();
        let center_x = area.position.x + (area.size.width as i32 - width as i32) / 2;
        let y = area.position.y + TOP_MARGIN;
        window
            .set_position(Position::Physical(PhysicalPosition::new(center_x.max(area.position.x), y)))
            .map_err(|error| error.to_string())?;
    }
    platform::apply_noactivate(window);
    Ok(())
}

/// Interface for the React shell: call when the user toggles pass-through.
#[tauri::command]
pub fn set_click_through(ignore: bool, window: WebviewWindow) -> Result<(), String> {
    // Tauri adds WS_EX_LAYERED together with WS_EX_TRANSPARENT; the latter
    // alone did not let clicks reach the window underneath WebView2.
    window
        .set_ignore_cursor_events(ignore)
        .map_err(|error| error.to_string())?;
    platform::apply_noactivate(&window);
    Ok(())
}
