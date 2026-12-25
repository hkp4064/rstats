# rstats

<img src="assets/icon.png" width="96" alt="rstats icon">

A lightweight cross-platform menu bar / system tray monitor written in Rust for macOS, Windows, and Ubuntu (Linux). I built it to learn Rust. It is inspired by [Stats](https://github.com/exelban/stats).

| Network | CPU | Memory | Storage |
| :---: | :---: | :---: | :---: |
| ![network panel](docs/network.png) | ![cpu panel](docs/cpu.png) | ![memory panel](docs/memory.png) | ![storage panel](docs/storage.png) |

## Features

* Live download and upload speed in the menu bar / system tray
* CPU usage with a graph and per-core bars
* Memory, swap, and storage usage (plus top CPU/memory processes)
* Local IP copy and optional speed test (Apple servers on macOS; Cloudflare on Linux and Windows)
* Shortcuts to Activity Monitor (macOS), System Monitor (Linux), and Task Manager (Windows)
* Light and dark mode

## Install

Download the artifact for your platform from the [latest release](https://github.com/hkp4064/rstats/releases/latest) (or from GitHub Actions artifacts on the `cross-platform` branch).

### macOS (Apple Silicon)

1. Download the zip from the latest release.
2. Unzip it and drag `rstats.app` into **Applications**.
3. Open it. macOS will most likely block it because the app isn't notarized by Apple. Click **Done** (not "Move to Trash").
4. Open **System Settings → Privacy & Security**, scroll down to **Security**, and click **Open Anyway** next to rstats.
5. Confirm with **Open Anyway** and your password or Touch ID.

You only need to do this the first time you open a downloaded version.

* **Not showing?** On macOS 26 or newer, check that rstats is allowed under **System Settings → Menu Bar**.
* **Start at login:** Add rstats under **System Settings → General → Login Items**.

### Windows

1. Download `rstats.exe` from the latest release.
2. Run it; the tray icon appears in the notification area (click to open the panel).

### Ubuntu / Linux

1. Install the runtime dependencies if not already present:

   ```bash
   sudo apt-get update
   sudo apt-get install -y libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libwebkit2gtk-4.1-dev
   ```

2. Download the `rstats` binary (or archive), mark it executable (`chmod +x rstats`), and run `./rstats`.

3. On GNOME, ensure an AppIndicator/StatusNotifier extension is enabled if your desktop hides tray icons.

## Build from source

### macOS

You need Xcode Command Line Tools and [Rust](https://rustup.rs).

```bash
git clone https://github.com/hkp4064/rstats.git
cd rstats
./scripts/bundle.sh
open target/rstats.app
```

### Windows

You need Visual Studio Build Tools (C++ workload) and [Rust](https://rustup.rs).

```powershell
git clone https://github.com/hkp4064/rstats.git
cd rstats
cargo build --release
.\target\release\rstats.exe
```

### Ubuntu / Linux

You need [Rust](https://rustup.rs) and the system headers:

```bash
sudo apt-get update
sudo apt-get install -y pkg-config libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libwebkit2gtk-4.1-dev
git clone https://github.com/hkp4064/rstats.git
cd rstats
cargo build --release
./target/release/rstats
```

## Feedback

Reviews and suggestions are welcome. Please open an issue.

## License

[MIT](LICENSE)
