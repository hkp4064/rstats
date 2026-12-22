# rstats

A lightweight macOS menu bar system monitor written in Rust.
I built it to learn Rust. It is inspired by [Stats](https://github.com/exelban/stats).

![rstats panel](docs/screenshot.png)

## Features

- Live download and upload speed in the menu bar
- CPU usage with a graph and per-core bars
- Memory and storage usage
- Shortcut to Activity Monitor
- Light and dark mode

## Run it

You need macOS, the Xcode Command Line Tools and [Rust](https://rustup.rs).

```bash
git clone https://github.com/hkp4064/rstats.git
cd rstats
cargo run --release
```

Click the speed in the menu bar to open the panel.

## Feedback

Reviews and suggestions are welcome. Please open an issue.

## License

[MIT](LICENSE)
