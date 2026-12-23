//! Tells the user why the app cannot start. No window exists at that point.

/// Shows the reason and ends the app.
pub fn abort(reason: &str) -> ! {
    show(
        "KickTrack kann nicht starten",
        &format!(
            "{reason}\n\nSchließe andere KickTrack-Fenster und versuche es noch einmal. \
             Deine Daten liegen weiterhin unter %APPDATA%\\KickTrack."
        ),
    );
    std::process::exit(1)
}

#[cfg(windows)]
fn show(title: &str, text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, MB_ICONERROR, MB_OK, MB_SETFOREGROUND,
    };

    let wide = |value: &str| -> Vec<u16> { value.encode_utf16().chain([0]).collect() };
    let (title, text) = (wide(title), wide(text));
    // SAFETY: Both strings end with a zero and live until the call returns. A
    // missing owner window is allowed.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
        );
    }
}

#[cfg(not(windows))]
fn show(title: &str, text: &str) {
    eprintln!("{title}\n\n{text}");
}
