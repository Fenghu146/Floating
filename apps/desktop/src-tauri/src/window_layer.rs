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
    use core_foundation_sys::mach_port::CFMachPortRef;
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, define_class, msg_send};
    use objc2_app_kit::{NSPanel, NSView};
    use objc2_foundation::{NSEdgeInsets, NSPoint, NSRect};
    use std::sync::{Mutex, OnceLock};
    use tauri::WebviewWindow;

    // The webview is 260x56 pt in the collapsed state and 380x260 pt when a
    // blocking card arrives; the visible pill starts 16 pt below the top edge.
    const BODY_TOP_INSET: f64 = 16.0;
    const BODY_CORNER_RADIUS: f64 = 26.0;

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

    fn inside_island(point: NSPoint, bounds: NSRect) -> bool {
        let top = bounds.size.height - BODY_TOP_INSET;
        if point.x < bounds.origin.x
            || point.x > bounds.origin.x + bounds.size.width
            || point.y < bounds.origin.y
            || point.y > top
        {
            return false;
        }
        let local_x = point.x - bounds.origin.x;
        let radius = BODY_CORNER_RADIUS.min(bounds.size.width / 2.0).min(top);
        let center_y = top - radius;
        let corner = if local_x < radius {
            Some((radius, center_y))
        } else if local_x > bounds.size.width - radius {
            Some((bounds.size.width - radius, center_y))
        } else {
            None
        };
        match corner {
            Some((cx, cy)) => {
                let dx = local_x - cx;
                let dy = point.y - bounds.origin.y - cy;
                dx * dx + dy * dy <= radius * radius
            }
            None => true,
        }
    }

    define_class!(
        #[unsafe(super(NSView))]
        #[thread_kind = objc2::MainThreadOnly]
        #[name = "FloatingHitTestView"]
        pub struct FloatingHitTestView;

        impl FloatingHitTestView {
            #[unsafe(method(hitTest:))]
            fn hit_test(&self, point: NSPoint) -> *mut AnyObject {
                let bounds: NSRect = self.bounds();
                if !inside_island(point, bounds) {
                    return std::ptr::null_mut();
                }
                unsafe {
                    let subviews: *mut AnyObject = msg_send![self, subviews];
                    let count: usize = msg_send![subviews, count];
                    if count == 0 {
                        return std::ptr::null_mut();
                    }
                    let child: *mut AnyObject = msg_send![subviews, objectAtIndex: 0usize];
                    msg_send![child, hitTest: point]
                }
            }
        }
    );

    unsafe impl objc2::runtime::NSObjectProtocol for FloatingHitTestView {}

    // Tauri/tao owns an NSWindow. Even with canBecomeKeyWindow disabled, macOS
    // activates the app when that window is clicked. The island therefore lives
    // in a real NSPanel: Tauri's webview content view is moved onto the panel,
    // and the original window stays hidden.
    static PANEL: OnceLock<Mutex<usize>> = OnceLock::new();
    // `true` means the React shell explicitly asked for whole-window pass-through;
    // the pointer watcher must not override that with the island-body rule.
    static MANUAL_IGNORE: OnceLock<Mutex<bool>> = OnceLock::new();
    static LAST_AUTO_IGNORE: OnceLock<Mutex<Option<bool>>> = OnceLock::new();
    static TAP_PORT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    static TAP_PERMISSION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    static TAP_RECOVERIES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    extern "C" {
        fn CGEventTapEnable(tap: CFMachPortRef, enable: u8);
        fn CGEventTapIsEnabled(tap: CFMachPortRef) -> u8;
        fn AXIsProcessTrusted() -> bool;
    }

    pub fn process_trusted() -> bool {
        unsafe { AXIsProcessTrusted() }
    }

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

            let hit_class = <FloatingHitTestView as objc2::ClassType>::class();
            let hit_view: *mut AnyObject = msg_send![hit_class, alloc];
            let hit_view: *mut AnyObject = msg_send![hit_view, initWithFrame: rect];
            let _: () = msg_send![hit_view, retain];
            // Top and bottom gaps in the wrapper would draw the same wrong hit
            // rectangle again; keep it filling the panel in both layout sizes.
            const SIZEABLE: usize = (1 << 1) | (1 << 4);
            let _: () = msg_send![hit_view, setAutoresizingMask: SIZEABLE];

            let _: () = msg_send![content, removeFromSuperview];
            let _: () = msg_send![hit_view, addSubview: content];
            let _: () = msg_send![panel, setContentView: hit_view];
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

    /// NSWindow consumes a click even when `contentView.hitTest:` returns nil.
    /// Ignoring mouse events while the pointer is outside the pill is what
    /// actually lets the click reach the app behind the transparent padding.
    /// Called from the HID event tap for mouse moves and clicks; no timer.
    pub fn on_pointer_event(screen_x: f64, screen_y: f64) {
        let Some(panel) = panel_ptr() else { return };
        if *MANUAL_IGNORE.get_or_init(|| Mutex::new(false)).lock().unwrap() {
            return;
        }
        unsafe {
            let frame: NSRect = msg_send![panel, frame];
            // CoreGraphics events use top-left screen coordinates; NSWindow
            // frames use AppKit's bottom-left origin.
            let screen_height = screen_metrics().ok().map(|(frame, _, _)| frame.size.height);
            let Some(screen_height) = screen_height else { return };
            let local = NSPoint::new(
                screen_x - frame.origin.x,
                screen_height - screen_y - frame.origin.y,
            );
            let bounds = NSRect::new(NSPoint::new(0.0, 0.0), frame.size);
            let ignore = !inside_island(local, bounds);
            let last = LAST_AUTO_IGNORE.get_or_init(|| Mutex::new(None));
            if *last.lock().unwrap() == Some(ignore) {
                return;
            }
            *last.lock().unwrap() = Some(ignore);
            let _: () = msg_send![panel, setIgnoresMouseEvents: if ignore { Bool::YES } else { Bool::NO }];
        }
    }

    /// Out-of-band tap events are delivered even when the tap mask only has
    /// mouse events. Re-enable here; otherwise the island silently starts
    /// eating clicks after a long session.
    pub fn on_tap_disabled(reason: core_graphics::event::CGEventType) {
        eprintln!("floating-desktop: CGEventTap disabled ({reason:?}); re-enabling");
        recover_tap();
    }

    pub fn install_tap_port(port: usize) {
        TAP_PORT.store(port, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn mark_permission_granted() {
        TAP_PERMISSION.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    fn recover_tap() {
        let port = TAP_PORT.load(std::sync::atomic::Ordering::Relaxed);
        if port == 0 {
            return;
        }
        unsafe { CGEventTapEnable(port as CFMachPortRef, 1) };
        TAP_RECOVERIES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    /// Test hook: actually disable the tap via CoreGraphics, then run the same
    /// recovery path used by the out-of-band callback.
    pub fn self_test_tap_recovery() {
        let port = TAP_PORT.load(std::sync::atomic::Ordering::Relaxed);
        if port == 0 {
            return;
        }
        let port = port as CFMachPortRef;
        unsafe { CGEventTapEnable(port, 0) };
        let disabled = unsafe { CGEventTapIsEnabled(port) } == 0;
        // Go through the same handler the out-of-band timeout/user-input events call.
        on_tap_disabled(core_graphics::event::CGEventType::TapDisabledByTimeout);
        let recovered = unsafe { CGEventTapIsEnabled(port) } != 0;
        eprintln!(
            "FLOATING_TEST_TAP_RECOVERY disabled={disabled} recovered={recovered} count={}",
            tap_recoveries()
        );
    }

    pub fn tap_recoveries() -> usize {
        TAP_RECOVERIES.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// No HID tap means we cannot know the pointer without a timer. Rather than
    /// leave a silent transparent click-eater, pass all clicks through and say
    /// so in the menu. Restoring permission requires an app restart.
    pub fn enter_no_permission_safe_mode() {
        TAP_PERMISSION.store(false, std::sync::atomic::Ordering::Relaxed);
        eprintln!(
            "floating-desktop: AXIsProcessTrusted=false（辅助功能/输入监视未授权）；\
             tap 即使创建成功也收不到事件，岛进入全窗透传安全模式，\
             需在 系统设置 > 隐私与安全性 授权后重启"
        );
        if let Some(panel) = panel_ptr() {
            unsafe {
                let _: () = msg_send![panel, setIgnoresMouseEvents: Bool::YES];
            }
        }
        *MANUAL_IGNORE.get_or_init(|| Mutex::new(false)).lock().unwrap() = true;
    }

    pub fn tap_permission_ok() -> bool {
        TAP_PERMISSION.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn set_click_through(ignore: bool) -> Result<(), String> {
        let panel = panel_ptr().ok_or("NSPanel not created")?;
        *MANUAL_IGNORE.get_or_init(|| Mutex::new(false)).lock().unwrap() = ignore;
        *LAST_AUTO_IGNORE.get_or_init(|| Mutex::new(None)).lock().unwrap() = None;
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

#[cfg(target_os = "macos")]
pub fn start_pointer_tap() {
    use core_foundation::base::TCFType;
    use core_foundation::runloop::{kCFRunLoopCommonModes, CFRunLoop};
    use core_graphics::event::{
        CallbackResult, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
        CGEventType,
    };

    if std::env::var_os("FLOATING_FORCE_TAP_DENIED").is_some() {
        eprintln!("floating-desktop: FLOATING_FORCE_TAP_DENIED=1 (test hook)");
        platform::enter_no_permission_safe_mode();
        return;
    }

    let trusted = platform::process_trusted();
    eprintln!("FLOATING_TAP_CREATE trusted={trusted}");

    // A HID-level, listen-only tap sees real and injected pointer events before
    // AppKit dispatches them; nothing wakes while the pointer is still.
    let tap = CGEventTap::new(
        CGEventTapLocation::HID,
        CGEventTapPlacement::HeadInsertEventTap,
        CGEventTapOptions::ListenOnly,
        vec![
            CGEventType::MouseMoved,
            CGEventType::LeftMouseDown,
            CGEventType::LeftMouseUp,
            CGEventType::RightMouseDown,
            CGEventType::RightMouseUp,
        ],
        |_proxy, kind, event| {
            match kind {
                CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
                    platform::on_tap_disabled(kind);
                }
                _ => {
                    let point = event.location();
                    platform::on_pointer_event(point.x, point.y);
                }
            }
            CallbackResult::Keep
        },
    );

    let Ok(tap) = tap else {
        eprintln!("FLOATING_TAP_CREATE tap=null");
        platform::enter_no_permission_safe_mode();
        return;
    };
    eprintln!("FLOATING_TAP_CREATE tap=nonnull");
    if !trusted {
        eprintln!("FLOATING_TAP_DROPPED tap=nonnull but untrusted");
        drop(tap);
        platform::enter_no_permission_safe_mode();
        return;
    }
    let source = tap
        .mach_port()
        .create_runloop_source(0)
        .expect("event tap runloop source");
    CFRunLoop::get_current().add_source(&source, unsafe { kCFRunLoopCommonModes });
    tap.enable();
    platform::install_tap_port(tap.mach_port().as_concrete_TypeRef() as usize);
    std::mem::forget(tap);
    platform::mark_permission_granted();
    eprintln!("FLOATING_TAP_READY");

    if std::env::var_os("FLOATING_TEST_TAP_RECOVERY").is_some() {
        platform::self_test_tap_recovery();
    }
}

#[cfg(target_os = "macos")]
pub fn tap_permission_ok() -> bool {
    platform::tap_permission_ok()
}

