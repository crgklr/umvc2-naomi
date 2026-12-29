//! Where the mouse is while files are held over the window: winit says that they are there, but not where.

use slint::winit_030::winit::window::Window;

/// The mouse's place in the window, in the screen's pixels.
#[cfg(target_os = "linux")]
pub fn place(window: &Window) -> Option<(f64, f64)> {
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use x11rb::protocol::xproto::ConnectionExt;
    let RawWindowHandle::Xlib(handle) = window.window_handle().ok()?.as_raw() else { return None };
    let (x, _) = x11rb::connect(None).ok()?;
    let at = x.query_pointer(u32::try_from(handle.window).ok()?).ok()?.reply().ok()?;
    Some((at.win_x.into(), at.win_y.into()))
}

#[cfg(windows)]
#[allow(unsafe_code)]
pub fn place(window: &Window) -> Option<(f64, f64)> {
    use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
    let mut at = POINT { x: 0, y: 0 };
    // SAFETY: it only writes to `at`, which outlives the call.
    if unsafe { GetCursorPos(&mut at) } == 0 {
        return None;
    }
    let corner = window.inner_position().ok()?;
    Some((f64::from(at.x - corner.x), f64::from(at.y - corner.y)))
}

/// macOS measures from the bottom of the window, in points.
#[cfg(target_os = "macos")]
pub fn place(window: &Window) -> Option<(f64, f64)> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    let app = NSApplication::sharedApplication(MainThreadMarker::new()?);
    // the app has only this window, and it need not be in front while something is dragged
    let shown = app.windows().iter().find(|shown| shown.isVisible())?;
    let at = shown.mouseLocationOutsideOfEventStream();
    let scale = window.scale_factor();
    let height = f64::from(window.inner_size().height);
    Some((at.x * scale, height - at.y * scale))
}
