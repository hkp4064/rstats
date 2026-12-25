// Linux (Ubuntu) versions of the functions in macos.rs
use crate::speed;
use std::process::Command;
use tao::dpi::PhysicalPosition;
use tao::event_loop::EventLoop;
use tao::platform::unix::{WindowBuilderExtUnix, WindowExtUnix};
use tao::window::{Window, WindowBuilder};
use tray_icon::menu::{Menu, MenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder};
use wry::{WebView, WebViewBuilder, WebViewBuilderExtUnix};

pub use super::curl_test::run_speed_test;

pub const MAIN_DISK: &str = "/";
pub const TRANSPARENT: bool = false;

// Wayland doesn't let an app place its own window, so run through X11
pub fn before_start() {
    // Safe here: no other threads exist yet
    unsafe { std::env::set_var("GDK_BACKEND", "x11") };
}

// Wired (en.., eth..) and Wi-Fi (wl..)
pub fn is_physical_network(name: &str) -> bool {
    name.starts_with("en") || name.starts_with("eth") || name.starts_with("wl")
}

pub fn setup_event_loop<T>(_event_loop: &mut EventLoop<T>) {}

pub fn setup_window(builder: WindowBuilder) -> WindowBuilder {
    builder.with_skip_taskbar(true)
}

pub fn round_corners(_window: &Window) {}

// Ubuntu doesn't report clicks on the tray icon, so it gets a menu
pub fn setup_tray(builder: TrayIconBuilder) -> TrayIconBuilder {
    let menu = Menu::new();
    for (id, label) in [("open", "Show / hide panel"), ("quit", "Quit")] {
        menu.append(&MenuItem::with_id(id, label, true, None))
            .expect("could not build the menu");
    }
    builder
        .with_icon(super::bar_icon())
        .with_menu(Box::new(menu))
}

// Top right corner, under the top bar
pub fn panel_position(window: &Window) -> Option<PhysicalPosition<f64>> {
    let screen = window.primary_monitor()?;
    let scale = screen.scale_factor();
    let x = screen.position().x as f64 + screen.size().width as f64
        - window.outer_size().width as f64
        - 8.0 * scale;
    let y = screen.position().y as f64 + 32.0 * scale;
    Some(PhysicalPosition::new(x, y))
}

pub fn build_webview(builder: WebViewBuilder, window: &Window) -> wry::Result<WebView> {
    builder.build_gtk(window.default_vbox().expect("window has no container"))
}

pub fn set_menu_title(tray: &TrayIcon, down: f64, up: f64) {
    tray.set_title(Some(format!("↓ {}  ↑ {}", speed(down), speed(up))));
}

pub fn highlight(_tray: &TrayIcon, _on: bool) {}

pub fn open_task_manager() {
    let _ = Command::new("gnome-system-monitor").spawn();
}

// Disk Usage Analyzer
pub fn open_storage_settings() {
    let _ = Command::new("baobab").spawn();
}

pub fn copy_to_clipboard(text: &str) {
    gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).set_text(text);
}
