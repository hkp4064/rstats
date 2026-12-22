use std::collections::VecDeque;
use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};
use sysinfo::{Disks, Networks, System};
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS, WindowBuilderExtMacOS};
use tao::window::WindowBuilder;
use tray_icon::{MouseButtonState, TrayIconBuilder, TrayIconEvent};
use wry::WebViewBuilder;

enum UserEvent {
    Tray(TrayIconEvent),
    Ui(String),
}

fn speed(b: f64) -> String {
    if b >= 1e6 {
        format!("{:.1} MB/s", b / 1e6)
    } else {
        format!("{:.0} KB/s", b / 1e3)
    }
}

const HISTORY: usize = 60; // 60 samples x 2 s = last 2 minutes

fn push_capped<T>(history: &mut VecDeque<T>, value: T) {
    if history.len() == HISTORY {
        history.pop_front();
    }
    history.push_back(value);
}

// (used, total) bytes of the main drive
fn disk_usage(disks: &Disks) -> (u64, u64) {
    disks
        .iter()
        .find(|d| d.mount_point() == Path::new("/"))
        .map(|d| (d.total_space() - d.available_space(), d.total_space()))
        .unwrap_or((0, 1))
}

fn main() {
    let mut event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    event_loop.set_activation_policy(ActivationPolicy::Accessory);

    let proxy = event_loop.create_proxy();
    TrayIconEvent::set_event_handler(Some(move |e| {
        let _ = proxy.send_event(UserEvent::Tray(e));
    }));

    // The panel: a hidden, borderless window that shows ui.html
    let window = WindowBuilder::new()
        .with_inner_size(LogicalSize::new(320.0, 480.0))
        .with_decorations(false)
        .with_resizable(false)
        .with_always_on_top(true)
        .with_visible(false)
        .with_transparent(true)
        .with_has_shadow(false)
        .build(&event_loop)
        .unwrap();

    let proxy = event_loop.create_proxy();
    let webview = WebViewBuilder::new()
        .with_transparent(true)
        .with_html(include_str!("ui.html"))
        .with_ipc_handler(move |req| {
            let _ = proxy.send_event(UserEvent::Ui(req.body().clone()));
        })
        .build(&window)
        .unwrap();

    let mut sys = System::new().expect("cannot read system info");
    let mut networks = Networks::new_with_refreshed_list().expect("cannot read networks");
    let mut disks = Disks::new_with_refreshed_list().expect("cannot read disks");
    let mut last = Instant::now();
    let mut next = Instant::now() + Duration::from_secs(2);
    let mut hidden_at = Instant::now();
    let mut tray = None;
    let mut cpu_history = VecDeque::with_capacity(HISTORY);
    let mut net_history = VecDeque::with_capacity(HISTORY);
    let (mut down_speed, mut up_speed) = (0.0, 0.0);
    let mut disk = disk_usage(&disks);
    let mut disk_checked = Instant::now();

    event_loop.run(move |event, _, flow| {
        let mut redraw = false;

        match event {
            Event::NewEvents(StartCause::Init) => {
                tray = Some(
                    TrayIconBuilder::new()
                        .with_title("Loading…")
                        .build()
                        .unwrap(),
                );
            }
            // Click the menu bar text to open or close the panel
            Event::UserEvent(UserEvent::Tray(TrayIconEvent::Click {
                button_state: MouseButtonState::Up,
                rect,
                ..
            })) => {
                if window.is_visible() {
                    window.set_visible(false);
                } else if hidden_at.elapsed() > Duration::from_millis(300) {
                    let x = rect.position.x + rect.size.width as f64 / 2.0
                        - window.outer_size().width as f64 / 2.0;
                    let y = rect.position.y + rect.size.height as f64 + 8.0;
                    window.set_outer_position(PhysicalPosition::new(x, y));
                    window.set_visible(true);
                    window.set_focus();
                    redraw = true; // show fresh data right away
                }
            }
            // Clicking anywhere else closes it
            Event::WindowEvent {
                event: WindowEvent::Focused(false),
                ..
            } => {
                if window.is_visible() {
                    window.set_visible(false);
                    hidden_at = Instant::now();
                }
            }
            Event::UserEvent(UserEvent::Ui(msg)) => match msg.as_str() {
                "quit" => *flow = ControlFlow::Exit,
                "monitor" => {
                    let _ = Command::new("open")
                        .args(["-a", "Activity Monitor"])
                        .spawn();
                }
                "hide" => window.set_visible(false),
                _ => {}
            },
            _ => {}
        }

        // Every 2 s: only what the menu bar and the graphs need
        if Instant::now() >= next {
            next = Instant::now() + Duration::from_secs(2);
            sys.refresh_cpu_usage();
            networks.refresh(true);

            let secs = last.elapsed().as_secs_f64();
            last = Instant::now();

            let (mut down, mut up) = (0u64, 0u64);
            for (name, data) in &networks {
                let name: &OsStr = name.as_ref();
                if name.to_string_lossy().starts_with("en") {
                    down += data.received();
                    up += data.transmitted();
                }
            }
            down_speed = down as f64 / secs;
            up_speed = up as f64 / secs;

            push_capped(&mut cpu_history, sys.global_cpu_usage());
            push_capped(&mut net_history, down_speed);

            if let Some(t) = &tray {
                t.set_title(Some(format!(
                    "↓ {}  ↑ {}",
                    speed(down_speed),
                    speed(up_speed)
                )));
            }

            // Disk space changes slowly
            if disk_checked.elapsed() >= Duration::from_secs(60) {
                disks.refresh(true);
                disk = disk_usage(&disks);
                disk_checked = Instant::now();
            }
            redraw = true;
        }

        // Touch the web view only while the panel is open
        if redraw && window.is_visible() {
            sys.refresh_memory();
            let cores: Vec<f32> = sys.cpus().iter().map(|c| c.usage()).collect();
            let _ = webview.evaluate_script(&format!(
                "window.update && update({{cpuHist:{cpu_history:?},netHist:{net_history:?},\
                 cores:{cores:?},ramUsed:{},ramTotal:{},diskUsed:{},diskTotal:{},\
                 down:{down_speed},up:{up_speed}}})",
                sys.used_memory(),
                sys.total_memory(),
                disk.0,
                disk.1,
            ));
        }

        if *flow != ControlFlow::Exit {
            *flow = ControlFlow::WaitUntil(next);
        }
    });
}
