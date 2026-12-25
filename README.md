# rstats

<img src="assets/icon.png" width="96" alt="rstats icon">

A lightweight macOS menu bar system monitor written in Rust.
I built it to learn Rust. It is inspired by [Stats](https://github.com/exelban/stats).

| Network | CPU | Memory | Storage |
| :---: | :---: | :---: | :---: |
| ![network panel](docs/network.png) | ![cpu panel](docs/cpu.png) | ![memory panel](docs/memory.png) | ![storage panel](docs/storage.png) |


## Features

- Live download and upload speed in the menu bar
- CPU usage with a graph and per-core bars
- Memory and storage usage
- Shortcut to Activity Monitor
- Light and dark mode

## Install

The download is built for Apple Silicon (M-series) Macs.

1. Download the zip from the [latest release](https://github.com/hkp4064/rstats/releases/latest).
2. Unzip it and drag `rstats.app` into **Applications**.
3. Open it. macOS will most likely block it, because the app isn't notarized by Apple. Click **Done** (not "Move to Trash").
4. Open **System Settings → Privacy & Security**, scroll down to **Security**, and click **Open Anyway** next to rstats.
5. Confirm with **Open Anyway** and your password or Touch ID.

You only need to do this the first time you open a downloaded version.

The network speed then appears in the menu bar. Click it to open the panel.

**Not showing?** On macOS 26 or newer, check that rstats is allowed under **System Settings → Menu Bar**.

**Start at login:** add rstats under **System Settings → General → Login Items**.

## Build from source

You need the Xcode Command Line Tools and [Rust](https://rustup.rs).

```bash
git clone https://github.com/hkp4064/rstats.git
cd rstats
./scripts/bundle.sh
open target/rstats.app
```

## Feedback

Reviews and suggestions are welcome. Please open an issue.

## License

[MIT](LICENSE)
