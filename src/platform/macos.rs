// Everything that only works on macOS. Windows and Linux get their own file
use crate::speed;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{
    NSColor, NSFont, NSFontAttributeName, NSFontWeightRegular, NSForegroundColorAttributeName,
    NSMutableParagraphStyle, NSParagraphStyleAttributeName, NSTextAlignment, NSTextTab,
};
use objc2_foundation::{NSArray, NSAttributedString, NSDictionary, NSString};
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tao::event_loop::EventLoop;
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS, WindowBuilderExtMacOS};
use tao::window::WindowBuilder;
use tray_icon::{TrayIcon, TrayIconBuilder};

pub const MAIN_DISK: &str = "/";
pub const TRANSPARENT: bool = true; // CSS draws the rounded corners

pub fn round_corners(_window: &tao::window::Window) {}

pub fn before_start() {}

pub fn panel_position(_window: &tao::window::Window) -> Option<tao::dpi::PhysicalPosition<f64>> {
    None
}

pub fn build_webview(
    builder: wry::WebViewBuilder,
    window: &tao::window::Window,
) -> wry::Result<wry::WebView> {
    builder.build(window)
}

// Wi-Fi and Ethernet are en0, en1, ...
pub fn is_physical_network(name: &str) -> bool {
    name.starts_with("en")
}

// Menu bar app: no Dock icon
pub fn setup_event_loop<T>(event_loop: &mut EventLoop<T>) {
    event_loop.set_activation_policy(ActivationPolicy::Accessory);
}

// The menu bar shows text, so no icon is needed
pub fn setup_tray(builder: TrayIconBuilder) -> TrayIconBuilder {
    builder
}

pub fn setup_window(builder: WindowBuilder) -> WindowBuilder {
    builder.with_has_shadow(false)
}

pub fn open_task_manager() {
    let _ = Command::new("open")
        .args(["-a", "Activity Monitor"])
        .spawn();
}

pub fn open_storage_settings() {
    let _ = Command::new("open")
        .arg("x-apple.systempreferences:com.apple.settings.Storage")
        .spawn();
}

pub fn copy_to_clipboard(text: &str) {
    if let Ok(mut child) = Command::new("pbcopy").stdin(Stdio::piped()).spawn() {
        if let Some(mut input) = child.stdin.take() {
            let _ = input.write_all(text.as_bytes());
        }
        let _ = child.wait();
    }
}

const MENU_WIDTH: f64 = 160.0;

// Download stays at the left edge and upload at the right edge (a right tab stop)
pub fn set_menu_title(tray: &TrayIcon, down: f64, up: f64) {
    let text = format!("↓ {}\t↑ {}", speed(down), speed(up));
    tray.set_title(Some(&text));
    let (Some(mtm), Some(item)) = (MainThreadMarker::new(), tray.ns_status_item()) else {
        return;
    };
    #[allow(unused_unsafe)]
    unsafe {
        item.setLength(MENU_WIDTH);
        let Some(button) = item.button(mtm) else {
            return;
        };
        let tab = NSTextTab::initWithTextAlignment_location_options(
            NSTextTab::alloc(),
            NSTextAlignment::Right,
            MENU_WIDTH - 14.0,
            &NSDictionary::new(),
        );
        let style = NSMutableParagraphStyle::new();
        style.setTabStops(Some(&NSArray::from_retained_slice(&[tab])));
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(13.0, NSFontWeightRegular);
        let color = NSColor::controlTextColor();
        let values: [&AnyObject; 3] = [&font, &color, &style];
        let attributes = NSDictionary::from_slices(
            &[
                NSFontAttributeName,
                NSForegroundColorAttributeName,
                NSParagraphStyleAttributeName,
            ],
            &values,
        );
        let title = NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            &NSString::from_str(&text),
            Some(&attributes),
        );
        button.setAttributedTitle(&title);
    }
}

// Keep the menu bar item highlighted while the panel is open
pub fn highlight(tray: &TrayIcon, on: bool) {
    if let (Some(mtm), Some(item)) = (MainThreadMarker::new(), tray.ns_status_item())
        && let Some(button) = item.button(mtm)
    {
        button.highlight(on);
    }
}

// Reads one number from the JSON printed by `networkQuality -c`
fn json_number(json: &str, key: &str) -> Option<f64> {
    let after = json.split(&format!("\"{key}\"")).nth(1)?;
    let value = after.trim_start_matches(|c: char| c == ':' || c.is_whitespace());
    value.split([',', '\n', '}']).next()?.trim().parse().ok()
}

const SPEED_TEST_LIMIT: Duration = Duration::from_secs(90);

// Uses Apple's built-in test on its own thread.
// The test is killed if it takes too long or is cancelled, so it can't keep using data
pub fn run_speed_test(cancel: &AtomicBool) -> String {
    let failed = |reason: &str| format!("speedFailed({reason:?})");
    let Ok(mut child) = Command::new("/usr/bin/networkQuality")
        .args(["-c", "-M", "30"]) // JSON output, finish within 30 s
        .stdout(Stdio::piped())
        .spawn()
    else {
        return failed("Could not start the test");
    };
    // Read while it runs, so a full pipe can't freeze the test
    let stdout = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut json = String::new();
        if let Some(mut out) = stdout {
            let _ = out.read_to_string(&mut json);
        }
        json
    });

    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if !cancel.load(Ordering::Relaxed) && started.elapsed() < SPEED_TEST_LIMIT => {
                std::thread::sleep(Duration::from_millis(200));
            }
            state => {
                let _ = child.kill();
                let _ = child.wait();
                return failed(if cancel.load(Ordering::Relaxed) {
                    "Cancelled"
                } else if state.is_err() {
                    "Lost track of the test"
                } else {
                    "Timed out"
                });
            }
        }
    }
    let json = reader.join().unwrap_or_default();
    match (
        json_number(&json, "dl_throughput"),
        json_number(&json, "ul_throughput"),
    ) {
        (Some(down), Some(up)) => {
            let ping = json_number(&json, "base_rtt").unwrap_or(0.0);
            format!("speedResult({down},{up},{ping})")
        }
        _ => {
            eprintln!("networkQuality output:\n{json}"); // shows in the terminal with cargo run
            match json_number(&json, "error_code") {
                Some(code) => failed(&format!("Failed (error {code})")),
                None => failed("Failed: no result"),
            }
        }
    }
}
