// Picks the code for the system being built
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

#[cfg(not(target_os = "macos"))]
mod curl_test;

// Tray icon for Windows and Linux: a green bar and a blue bar
#[cfg(not(target_os = "macos"))]
pub fn bar_icon() -> tray_icon::Icon {
    let mut pixels = Vec::with_capacity(32 * 32 * 4);
    for y in 0..32 {
        for x in 0..32 {
            let color: [u8; 4] = match (x, y) {
                (5..=12, 4..=27) => [63, 203, 159, 255],
                (19..=26, 4..=27) => [108, 155, 255, 255],
                _ => [0, 0, 0, 0],
            };
            pixels.extend_from_slice(&color);
        }
    }
    tray_icon::Icon::from_rgba(pixels, 32, 32).expect("bad icon")
}
