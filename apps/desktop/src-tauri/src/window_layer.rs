#[cfg(not(target_os = "macos"))]
use tauri::{PhysicalPosition, PhysicalSize, Position, Size};
use tauri::{Manager, WebviewWindow};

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
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, define_class, msg_send};
    use objc2_app_kit::NSPanel;
    use objc2_foundation::{NSEdgeInsets, NSRect};
    use std::sync::{Mutex, OnceLock};
    use tauri::WebviewWindow;

    define_class!(
        #[unsafe(super(NSPanel))]
        #[name = "FloatingIslandPanel"]
        pub struct FloatingIslandPanel;

        impl FloatingIslandPanel {
            #[unsafe(method(canBecomeKeyWindow))]
            fn can_become_key_window(&self) -> Bool {
                Bool::NO
            }

            #[unsafe(method(canBecomeMainWindow))]
            fn can_become_main_window(&self) -> Bool {
                Bool::NO
            }
        }
    );

    // Tauri/tao owns an NSWindow. Even with canBecomeKeyWindow disabled, macOS
    // activates the app when that window is clicked. The island therefore lives
    // in a real NSPanel: Tauri's webview content view is moved onto the panel,
    // and the original window stays hidden.
    static PANEL: OnceLock<Mutex<usize>> = OnceLock::new();

    fn panel_ptr() -> Option<*mut AnyObject> {
        let value = *PANEL.get_or_init(|| Mutex::new(0)).lock().ok()?;
        (value != 0).then_some(value as *mut AnyObject)
    }

    fn screen_metrics() -> Result<(NSRect, f64, f64), String> {
        unsafe {
            let screen: *mut AnyObject = msg_send![class!(NSScreen), mainScreen];
            if screen.is_null() {
                return Err("no main NSScreen".into());
            }
            let frame: NSRect = msg_send![screen, frame];
            let visible: NSRect = msg_send![screen, visibleFrame];
            let insets: NSEdgeInsets = msg_send![screen, safeAreaInsets];
            let scale: f64 = msg_send![screen, backingScaleFactor];
            let menu_bar = frame.size.height - (visible.origin.y + visible.size.height);
            Ok((frame, scale, insets.top.max(menu_bar)))
        }
    }

    pub fn apply_initial(window: &WebviewWindow) -> Result<(), String> {
        let handle = window.ns_window().map_err(|error| error.to_string())?;
        unsafe {
            let ns_window = handle as *mut AnyObject;
            let content: *mut AnyObject = msg_send![ns_window, contentView];
            if content.is_null() {
                return Err("main window has no content view".into());
            }

            let panel_class = <FloatingIslandPanel as objc2::ClassType>::class();
            let panel: *mut AnyObject = msg_send![panel_class, alloc];
            let rect = NSRect::new(
                objc2_foundation::NSPoint::new(0.0, 0.0),
                objc2_foundation::NSSize::new(260.0, 56.0),
            );
            // Borderless | NonactivatingPanel.
            const STYLE_MASK: usize = 1 << 7;
            // CanJoinAllSpaces | Stationary | IgnoresCycle | FullScreenAuxiliary.
            const BEHAVIOR: usize = (1 << 0) | (1 << 4) | (1 << 6) | (1 << 8);
            let panel: *mut AnyObject = msg_send![panel,
                initWithContentRect: rect,
                styleMask: STYLE_MASK,
                backing: 2usize, // NSBackingStoreBuffered
                defer: Bool::NO
            ];
            if panel.is_null() {
                return Err("NSPanel allocation failed".into());
            }
            let _: () = msg_send![panel, retain];

            let clear: *mut AnyObject = msg_send![class!(NSColor), clearColor];
            let _: () = msg_send![panel, setBackgroundColor: clear];
            let _: () = msg_send![panel, setOpaque: Bool::NO];
            let _: () = msg_send![panel, setHasShadow: Bool::NO];
            let _: () = msg_send![panel, setFloatingPanel: Bool::YES];
            let _: () = msg_send![panel, setBecomesKeyOnlyIfNeeded: Bool::YES];
            let _: () = msg_send![panel, setHidesOnDeactivate: Bool::NO];
            let _: () = msg_send![panel, setCollectionBehavior: BEHAVIOR];
            // NSFloatingWindowLevel: above normal app windows, including fullscreen.
            let _: () = msg_send![panel, setLevel: 3i64];

            let _: () = msg_send![content, removeFromSuperview];
            let _: () = msg_send![panel, setContentView: content];
            let none: *mut AnyObject = std::ptr::null_mut();
            let _: () = msg_send![ns_window, orderOut: none];
            let _: () = msg_send![panel, orderFrontRegardless];

            *PANEL.get_or_init(|| Mutex::new(0)).lock().unwrap() = panel as usize;
        }
        Ok(())
    }

    pub fn apply_layout(width: u32, height: u32, top_margin: i32) -> Result<(), String> {
        let panel = panel_ptr().ok_or("NSPanel not created")?;
        let (frame, scale, reserved_top) = screen_metrics()?;
        let width = width as f64 / scale;
        let height = height as f64 / scale;
        let margin = top_margin as f64 / scale;
        let rect = NSRect::new(
            objc2_foundation::NSPoint::new(
                frame.origin.x + (frame.size.width - width) / 2.0,
                frame.size.height - reserved_top - margin - height,
            ),
            objc2_foundation::NSSize::new(width, height),
        );
        unsafe {
            let _: () = msg_send![panel, setFrame: rect, display: Bool::YES];
            let _: () = msg_send![panel, orderFrontRegardless];
        }
        Ok(())
    }

    pub fn set_click_through(ignore: bool) -> Result<(), String> {
        let panel = panel_ptr().ok_or("NSPanel not created")?;
        unsafe {
            let _: () = msg_send![panel, setIgnoresMouseEvents: if ignore { Bool::YES } else { Bool::NO }];
        }
        Ok(())
    }

    pub fn set_visible(visible: bool) -> Result<(), String> {
        let panel = panel_ptr().ok_or("NSPanel not created")?;
        unsafe {
            if visible {
                let _: () = msg_send![panel, orderFrontRegardless];
            } else {
                let none: *mut AnyObject = std::ptr::null_mut();
                let _: () = msg_send![panel, orderOut: none];
            }
        }
        Ok(())
    }

    pub fn is_visible() -> bool {
        unsafe {
            let Some(panel) = panel_ptr() else { return false };
            let visible: Bool = msg_send![panel, isVisible];
            visible.is_true()
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod platform {
    use tauri::WebviewWindow;
    pub fn apply_noactivate(_window: &WebviewWindow) {}
}

pub fn apply_initial(window: &WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        platform::apply_initial(window)?;
        let (width, height) = layout_size(false);
        return platform::apply_layout(width, height, TOP_MARGIN);
    }

    #[cfg(not(target_os = "macos"))]
    {
        window
            .set_always_on_top(true)
            .map_err(|error| error.to_string())?;
        platform::apply_noactivate(window);
        apply_layout(window, false)
    }
}

fn layout_size(blocking: bool) -> (u32, u32) {
    if blocking {
        BLOCKING_SIZE
    } else {
        COLLAPSED_SIZE
    }
}

pub fn apply_layout(window: &WebviewWindow, blocking: bool) -> Result<(), String> {
    let (width, height) = layout_size(blocking);
    #[cfg(target_os = "macos")]
    {
        // Layouts arrive from Core's async task; AppKit calls must run on the main thread.
        let handle = window.app_handle().clone();
        return handle
            .run_on_main_thread(move || {
                if let Err(error) = platform::apply_layout(width, height, TOP_MARGIN) {
                    eprintln!("floating-desktop: NSPanel layout failed: {error}");
                }
            })
            .map_err(|error| error.to_string());
    }

    #[cfg(not(target_os = "macos"))]
    {
        window
            .set_size(Size::Physical(PhysicalSize::new(width, height)))
            .map_err(|error| error.to_string())?;
        if let Some(monitor) = window.current_monitor().map_err(|error| error.to_string())? {
            let area = monitor.work_area();
            let center_x = area.position.x + (area.size.width as i32 - width as i32) / 2;
            let y = area.position.y + TOP_MARGIN;
            window
                .set_position(Position::Physical(PhysicalPosition::new(
                    center_x.max(area.position.x),
                    y,
                )))
                .map_err(|error| error.to_string())?;
        }
        platform::apply_noactivate(window);
        Ok(())
    }
}

/// Interface for the React shell: call when the user toggles pass-through.
#[tauri::command]
pub fn set_click_through(ignore: bool, window: WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let _ = window;
        return platform::set_click_through(ignore);
    }

    #[cfg(not(target_os = "macos"))]
    {
        // Tauri adds WS_EX_LAYERED together with WS_EX_TRANSPARENT; the latter
        // alone did not let clicks reach the window underneath WebView2.
        window
            .set_ignore_cursor_events(ignore)
            .map_err(|error| error.to_string())?;
        platform::apply_noactivate(&window);
        Ok(())
    }
}

#[cfg(target_os = "macos")]
pub fn set_panel_visible(visible: bool) -> Result<(), String> {
    platform::set_visible(visible)
}

#[cfg(target_os = "macos")]
pub fn panel_is_visible() -> bool {
    platform::is_visible()
}
