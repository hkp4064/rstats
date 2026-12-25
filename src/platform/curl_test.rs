use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const NULL: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };

fn curl_command() -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new("curl");
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    command
}

// Windows and Linux have no networkQuality, so this uses curl with Cloudflare's test server.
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
        let child = curl_command()
            .args(["--silent", "--output", NULL, "--write-out", format])
            .args(args)
            .stdout(Stdio::piped())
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
