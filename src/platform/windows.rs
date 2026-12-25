// Windows versions of the functions in macos.rs
use crate::speed;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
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

// Windows has no networkQuality, so this uses the built-in curl with Cloudflare's test server.
// At most 2 x 25 MB down and 10 MB up, to save data and avoid the server's limits
const SERVER: &str = "https://speed.cloudflare.com";

pub fn run_speed_test(cancel: &AtomicBool) -> String {
    let file = std::env::temp_dir().join("rstats-upload.bin");
    let result = measure(&file, cancel);
    let _ = std::fs::remove_file(&file);
    match result {
        Ok((down, up, ping)) => format!("speedResult({down},{up},{ping})"),
        Err(reason) => format!("speedFailed({reason:?})"),
    }
}

// (download bits/s, upload bits/s, ping ms)
fn measure(file: &Path, cancel: &AtomicBool) -> Result<(f64, f64, f64), String> {
    let download = vec![
        "--max-time".to_string(),
        "10".to_string(),
        format!("{SERVER}/__down?bytes=25000000"),
    ];
    let (down, ping) = curl(&[download.clone(), download], cancel)?;

    std::fs::write(file, vec![0u8; 10_000_000]).map_err(|_| "Could not prepare the upload")?;
    let upload = vec![
        "--max-time".to_string(),
        "15".to_string(),
        "--data-binary".to_string(),
        format!("@{}", file.display()),
        format!("{SERVER}/__up"),
    ];
    let (up, _) = curl(&[upload], cancel)?;
    Ok((down * 8.0, up * 8.0, ping))
}

// Runs the requests together. Returns total bytes/s and the connect time in ms
fn curl(requests: &[Vec<String>], cancel: &AtomicBool) -> Result<(f64, f64), String> {
    let upload = requests[0].iter().any(|a| a == "--data-binary");
    let format = if upload {
        "%{http_code} %{speed_upload} %{time_connect}"
    } else {
        "%{http_code} %{speed_download} %{time_connect}"
    };
    let mut children = Vec::new();
    for args in requests {
        let child = Command::new("curl")
            .args(["--silent", "--output", "NUL", "--write-out", format])
            .args(args)
            .stdout(Stdio::piped())
            .creation_flags(NO_CONSOLE)
            .spawn()
            .map_err(|_| "Could not start curl")?;
        children.push(child);
    }

    // Wait for all of them, stopping at once if cancelled
    while children.iter_mut().any(|c| matches!(c.try_wait(), Ok(None))) {
        if cancel.load(Ordering::Relaxed) {
            for child in &mut children {
                let _ = child.kill();
                let _ = child.wait();
            }
            return Err("Cancelled".to_string());
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    let (mut total, mut ping) = (0.0, 0.0);
    for child in children {
        let output = child.wait_with_output().map_err(|_| "Lost track of the test")?;
        let text = String::from_utf8_lossy(&output.stdout);
        let mut values = text.split_whitespace().map(|v| v.parse::<f64>().unwrap_or(0.0));
        let code = values.next().unwrap_or(0.0);
        if code == 429.0 {
            return Err("Server is busy, try again later".to_string());
        }
        if code >= 300.0 {
            return Err(format!("Server refused (HTTP {code})"));
        }
        total += values.next().unwrap_or(0.0);
        ping = values.next().unwrap_or(0.0) * 1000.0;
    }
    if total <= 0.0 {
        return Err("Failed: no connection".to_string());
    }
    Ok((total, ping))
}
