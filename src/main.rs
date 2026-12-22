use std::ffi::OsStr;
use std::path::Path;
use std::time::{Duration, Instant};
use sysinfo::{Disks, Networks, System};
use tao::event::{Event, StartCause};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
use tray_icon::TrayIconBuilder;
use tray_icon::menu::{Menu, PredefinedMenuItem};

fn speed(bytes_per_sec: f64) -> String {
    if bytes_per_sec >= 1_000_000.0 {
        format!("{:.1}M", bytes_per_sec / 1_000_000.0)
    } else {
        format!("{:.0}K", bytes_per_sec / 1_000.0)
    }
}

fn main() {
    let mut event_loop = EventLoopBuilder::new().build();
    event_loop.set_activation_policy(ActivationPolicy::Accessory); // no Dock icon

    let mut sys = System::new().expect("cannot read system info");
    let mut networks = Networks::new_with_refreshed_list().expect("cannot read networks");
    let mut disks = Disks::new_with_refreshed_list().expect("cannot read disks");
    let mut last = Instant::now();
    let mut tray = None;

    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_secs(2));

        match event {
            Event::NewEvents(StartCause::Init) => {
                let menu = Menu::new();
                menu.append(&PredefinedMenuItem::quit(None)).unwrap();
                tray = Some(
                    TrayIconBuilder::new()
                        .with_title("Loading…")
                        .with_menu(Box::new(menu))
                        .build()
                        .unwrap(),
                );
            }
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                sys.refresh_cpu_usage();
                sys.refresh_memory();
                networks.refresh(true);
                disks.refresh(true);

                let secs = last.elapsed().as_secs_f64();
                last = Instant::now();

                let ram = sys.used_memory() as f64 / sys.total_memory() as f64 * 100.0;

                // Count only Wi-Fi/Ethernet interfaces (en0, en1, ...)
                let (mut down, mut up) = (0u64, 0u64);
                for (name, data) in &networks {
                    let name: &OsStr = name.as_ref();
                    if name.to_string_lossy().starts_with("en") {
                        down += data.received();
                        up += data.transmitted();
                    }
                }

                // Space used on the main drive
                let disk = disks
                    .iter()
                    .find(|d| d.mount_point() == Path::new("/"))
                    .map(|d| {
                        (d.total_space() - d.available_space()) as f64 / d.total_space() as f64
                            * 100.0
                    })
                    .unwrap_or(0.0);

                if let Some(t) = &tray {
                    t.set_title(Some(format!(
                        "CPU {:.0}% RAM {:.0}% SSD {:.0}% ↓{} ↑{}",
                        sys.global_cpu_usage(),
                        ram,
                        disk,
                        speed(down as f64 / secs),
                        speed(up as f64 / secs),
                    )));
                }
            }
            _ => {}
        }
    });
}
