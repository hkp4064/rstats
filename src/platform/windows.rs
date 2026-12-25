// Windows versions of the functions in macos.rs
use crate::speed;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
use tao::event_loop::EventLoop;
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Window, WindowBuilder};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;

pub const MAIN_DISK: &str = "C:\\";
pub const TRANSPARENT: bool = false; // transparency left white corners

// Ask Windows 11 to round the window (Windows 10 stays square)
pub fn round_corners(window: &Window) {
    let preference: u32 = 2; // DWMWCP_ROUND
    unsafe {
        DwmSetWindowAttribute(
            window.hwnd() as _,
            33, // DWMWA_WINDOW_CORNER_PREFERENCE
            &preference as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
    }
}
const NO_CONSOLE: u32 = 0x0800_0000; // stops a black window from flashing

// Default English adapter names
pub fn is_physical_network(name: &str) -> bool {
    name.starts_with("Wi-Fi") || name.starts_with("Ethernet")
}

pub fn setup_event_loop<T>(_event_loop: &mut EventLoop<T>) {}

pub fn setup_window(builder: WindowBuilder) -> WindowBuilder {
    builder.with_skip_taskbar(true)
}

// Windows needs an icon: a green down bar and a blue up bar, drawn in code
pub fn setup_tray(builder: TrayIconBuilder) -> TrayIconBuilder {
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
    builder.with_icon(Icon::from_rgba(pixels, 32, 32).expect("bad icon"))
}

// The tray can't show text, so the speed goes in the hover tooltip
pub fn set_menu_title(tray: &TrayIcon, down: f64, up: f64) {
    let _ = tray.set_tooltip(Some(format!("↓ {}  ↑ {}", speed(down), speed(up))));
}

pub fn highlight(_tray: &TrayIcon, _on: bool) {}

fn start(target: &str) {
    let _ = Command::new("cmd")
        .args(["/C", "start", "", target])
        .creation_flags(NO_CONSOLE)
        .spawn();
}

pub fn open_task_manager() {
    start("taskmgr");
}

pub fn open_storage_settings() {
    start("ms-settings:storagesense");
}

pub fn copy_to_clipboard(text: &str) {
    let child = Command::new("clip")
        .stdin(Stdio::piped())
        .creation_flags(NO_CONSOLE)
        .spawn();
    if let Ok(mut child) = child {
        if let Some(mut input) = child.stdin.take() {
            let _ = input.write_all(text.as_bytes());
        }
        let _ = child.wait();
    }
}

pub fn run_speed_test(_cancel: &AtomicBool) -> String {
    "speedFailed(\"Not available on Windows yet\")".to_string()
}
