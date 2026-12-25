// No console window in Windows release builds
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod platform;

use std::collections::{HashMap, VecDeque};
use std::ffi::OsStr;
use std::net::IpAddr;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use sysinfo::{Disks, Networks, ProcessesToUpdate, System};
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use tray_icon::{MouseButtonState, TrayIconBuilder, TrayIconEvent};
use wry::WebViewBuilder;

enum UserEvent {
    Tray(TrayIconEvent),
    Ui(String),
    SpeedTest(String),
}

fn speed(b: f64) -> String {
    if b >= 1e6 {
        format!("{:.1} MB/s", b / 1e6)
    } else {
        format!("{:.0} KB/s", b / 1e3)
    }
}

const HISTORY: usize = 120; // 120 samples x 1 s = last 2 minutes

fn push_capped<T>(history: &mut VecDeque<T>, value: T) {
    if history.len() == HISTORY {
        history.pop_front();
    }
    history.push_back(value);
}

// IPv4 address of Wi-Fi/Ethernet, empty when offline
fn local_ip(networks: &Networks) -> String {
    for (name, data) in networks {
        let name: &OsStr = name.as_ref();
        if !platform::is_physical_network(&name.to_string_lossy()) {
            continue;
        }
        for net in data.ip_networks() {
            if let IpAddr::V4(ip) = net.addr
                && !ip.is_link_local()
            {
                return ip.to_string();
            }
        }
    }
    String::new()
}

// Top 5 apps as a JS array; processes with the same name are added together
fn top_processes(sys: &System, by_memory: bool) -> String {
    let mut totals: HashMap<String, f64> = HashMap::new();
    for process in sys.processes().values() {
        let value = if by_memory {
            process.memory() as f64
        } else {
            process.cpu_usage() as f64
        };
        let name = process.name().to_string_lossy();
        let app = name.split(" Helper").next().unwrap_or_default().to_string();
        *totals.entry(app).or_default() += value;
    }
    let mut list: Vec<_> = totals.into_iter().collect();
    list.sort_by(|a, b| b.1.total_cmp(&a.1));
    let rows: Vec<String> = list
        .iter()
        .take(5)
        .map(|(name, value)| format!("[{name:?},{value}]"))
        .collect();
    format!("[{}]", rows.join(","))
}

// (used, total) bytes of the main drive
fn disk_usage(disks: &Disks) -> (u64, u64) {
    disks
        .iter()
        .find(|d| d.mount_point() == Path::new(platform::MAIN_DISK))
        .map(|d| (d.total_space() - d.available_space(), d.total_space()))
        .unwrap_or((0, 1))
}

fn main() {
    platform::before_start();

    let mut event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    platform::setup_event_loop(&mut event_loop);

    let proxy = event_loop.create_proxy();
    TrayIconEvent::set_event_handler(Some(move |e| {
        let _ = proxy.send_event(UserEvent::Tray(e));
    }));

    // Tray menu items (used on Linux) arrive like messages from the panel
    let proxy = event_loop.create_proxy();
    tray_icon::menu::MenuEvent::set_event_handler(Some(Arc::new(
        move |e: tray_icon::menu::MenuEvent| {
            let _ = proxy.send_event(UserEvent::Ui(e.id.0));
        },
    )));

    // The panel: a hidden, borderless window that shows ui.html
    let builder = WindowBuilder::new()
        .with_inner_size(LogicalSize::new(320.0, 520.0))
        .with_decorations(false)
        .with_resizable(false)
        .with_always_on_top(true)
        .with_visible(false)
        .with_transparent(platform::TRANSPARENT);
    let window = platform::setup_window(builder).build(&event_loop).unwrap();

    platform::round_corners(&window);

    let proxy = event_loop.create_proxy();
    let builder = WebViewBuilder::new()
        .with_transparent(platform::TRANSPARENT)
        .with_html(include_str!("ui.html"))
        .with_ipc_handler(move |req| {
            let _ = proxy.send_event(UserEvent::Ui(req.body().clone()));
        });
    let webview = platform::build_webview(builder, &window).unwrap();

    let mut sys = System::new().expect("cannot read system info");
    let mut networks = Networks::new_with_refreshed_list().expect("cannot read networks");
    let mut disks = Disks::new_with_refreshed_list().expect("cannot read disks");
    let mut last = Instant::now();
    let mut next = Instant::now() + Duration::from_secs(1);
    let mut hidden_at = Instant::now();
    let mut tray = None;
    let speed_proxy = event_loop.create_proxy();
    let mut testing = false;
    let cancel = Arc::new(AtomicBool::new(false));
    let mut test_thread = None;
    let mut cpu_history = VecDeque::with_capacity(HISTORY);
    let mut down_history = VecDeque::with_capacity(HISTORY);
    let mut up_history = VecDeque::with_capacity(HISTORY);
    let (mut total_down, mut total_up) = (0u64, 0u64);
    let (mut down_speed, mut up_speed) = (0.0, 0.0);
    let mut disk = disk_usage(&disks);
    let mut disk_checked = Instant::now();
    let mut tab = 0u8; // 0 network, 1 CPU, 2 memory, 3 storage
    let mut top = String::from("[]");
    let mut io_checked = Instant::now();
    let (mut read_speed, mut write_speed) = (0.0, 0.0);

    event_loop.run(move |event, _, flow| {
        let mut redraw = false;

        match event {
            Event::NewEvents(StartCause::Init) => {
                let builder = TrayIconBuilder::new().with_title("Loading…");
                let icon = platform::setup_tray(builder).build().unwrap();
                tray = Some(icon);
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
                    let width = window.outer_size().width as f64;
                    let mut x = rect.position.x + rect.size.width as f64 - width;
                    let screen = window.available_monitors().find(|m| {
                        let left = m.position().x as f64;
                        rect.position.x >= left && rect.position.x < left + m.size().width as f64
                    });
                    // Below a top menu bar, above a bottom taskbar
                    let mut y = rect.position.y + rect.size.height as f64;
                    if let Some(m) = screen {
                        let middle = m.position().y as f64 + m.size().height as f64 / 2.0;
                        if rect.position.y > middle {
                            y = rect.position.y - window.outer_size().height as f64;
                        }
                        let left = m.position().x as f64;
                        x = x.min(left + m.size().width as f64 - width - 12.0).max(left + 12.0);
                    }
                    window.set_outer_position(PhysicalPosition::new(x, y));
                    window.set_visible(true);
                    window.set_focus();
                    redraw = true; // show fresh data right away
                }
            }
            // Clicking anywhere else closes it
            Event::WindowEvent { event: WindowEvent::Focused(false), .. } => {
                if window.is_visible() {
                    window.set_visible(false);
                    hidden_at = Instant::now();
                }
            }
            Event::UserEvent(UserEvent::SpeedTest(script)) => {
                testing = false;
                let _ = webview.evaluate_script(&script);
            }
            Event::UserEvent(UserEvent::Ui(msg)) => match msg.as_str() {
                "quit" => {
                    // Stop a running test first, or it would outlive the app
                    cancel.store(true, Ordering::Relaxed);
                    if let Some(thread) = test_thread.take() {
                        let _ = std::thread::JoinHandle::join(thread);
                    }
                    *flow = ControlFlow::Exit;
                }
                "cancel" => cancel.store(true, Ordering::Relaxed),
                "monitor" => platform::open_task_manager(),
                "hide" => window.set_visible(false),
                "open" => {
                    if window.is_visible() {
                        window.set_visible(false);
                    } else {
                        if let Some(position) = platform::panel_position(&window) {
                            window.set_outer_position(position);
                        }
                        window.set_visible(true);
                        window.set_focus();
                        redraw = true;
                    }
                }
                "reset" => {
                    down_history.clear();
                    up_history.clear();
                    cpu_history.clear();
                    total_down = 0;
                    total_up = 0;
                    redraw = true;
                }
                "speedtest" if !testing => {
                    testing = true;
                    cancel.store(false, Ordering::Relaxed);
                    let flag = cancel.clone();
                    let proxy = speed_proxy.clone();
                    test_thread = Some(std::thread::spawn(move || {
                        let _ = proxy.send_event(UserEvent::SpeedTest(platform::run_speed_test(&flag)));
                    }));
                }
                "tab0" | "tab1" | "tab2" | "tab3" => {
                    tab = msg.as_bytes()[3] - b'0';
                    redraw = true;
                }
                "storage" => platform::open_storage_settings(),
                "copyip" => platform::copy_to_clipboard(&local_ip(&networks)),
                _ => {}
            },
            _ => {}
        }

        // Every second: only what the menu bar and the graphs need
        if Instant::now() >= next {
            next = Instant::now() + Duration::from_secs(1);
            sys.refresh_cpu_usage();
            networks.refresh(true);

            let secs = last.elapsed().as_secs_f64();
            last = Instant::now();

            let (mut down, mut up) = (0u64, 0u64);
            for (name, data) in &networks {
                let name: &OsStr = name.as_ref();
                if platform::is_physical_network(&name.to_string_lossy()) {
                    down += data.received();
                    up += data.transmitted();
                }
            }
            total_down += down;
            total_up += up;
            down_speed = down as f64 / secs;
            up_speed = up as f64 / secs;

            push_capped(&mut cpu_history, sys.global_cpu_usage());
            push_capped(&mut down_history, down_speed);
            push_capped(&mut up_history, up_speed);

            if let Some(t) = &tray {
                platform::set_menu_title(t, down_speed, up_speed);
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
            // Costly reads happen only for the tab being viewed
            if tab == 1 || tab == 2 {
                sys.refresh_processes(ProcessesToUpdate::All, true);
                top = top_processes(&sys, tab == 2);
            }
            if tab == 3 && io_checked.elapsed() >= Duration::from_secs(1) {
                disks.refresh(true);
                let secs = io_checked.elapsed().as_secs_f64();
                io_checked = Instant::now();
                if let Some(d) = disks.iter().find(|d| d.mount_point() == Path::new(platform::MAIN_DISK)) {
                    read_speed = d.usage().read_bytes as f64 / secs;
                    write_speed = d.usage().written_bytes as f64 / secs;
                }
                disk = disk_usage(&disks);
            }
            let cores: Vec<f32> = sys.cpus().iter().map(|c| c.usage()).collect();
            let _ = webview.evaluate_script(&format!(
                "window.update && update({{cpuHist:{cpu_history:?},downHist:{down_history:?},upHist:{up_history:?},\
                 cores:{cores:?},ramUsed:{},ramTotal:{},diskUsed:{},diskTotal:{},\
                 down:{down_speed},up:{up_speed},\
                 totalDown:{total_down},totalUp:{total_up},\
                 swapUsed:{},swapTotal:{},read:{read_speed},write:{write_speed},top:{top},ip:{:?}}})",
                sys.used_memory(),
                sys.total_memory(),
                disk.0,
                disk.1,
                sys.used_swap(),
                sys.total_swap(),
                local_ip(&networks),
            ));
        }

        if let Some(t) = &tray {
            platform::highlight(t, window.is_visible());
        }

        if *flow != ControlFlow::Exit {
            *flow = ControlFlow::WaitUntil(next);
        }
    });
}
