# Vitals Island

A small glass pill that floats at the top centre of your screen and shows your system's vitals at a glance: **disk**, **RAM**, **GPU** and **temperature**. Hover over it and it springs open into four live rings.

Built with Rust and [Tauri 2](https://tauri.app). Runs on **Windows**, **macOS** and **Linux (Ubuntu and others)**.

<p align="center"><img src="docs/demo.gif" alt="Vitals Island: a dark glass pill at the top of the screen showing temperature, RAM, GPU and disk; on hover it expands into four rings" width="600"></p>
<p align="center"><sub>Recorded from the design mockup with simulated values.</sub></p>

| Collapsed | Expanded (on hover) |
|---|---|
| hottest temperature · RAM % · GPU % · disk % | rings for Disk, RAM, GPU (with VRAM) and Temp (CPU and GPU) |

The design mockup is in [`docs/mockup.html`](docs/mockup.html). Open it in a browser to try it with simulated data.

## Install

Download the installer for your system from the [Releases](../../releases) page:

| System | File |
|---|---|
| Windows | `.msi` or `-setup.exe` |
| macOS (Apple Silicon) | `aarch64.dmg` |
| macOS (Intel) | `x64.dmg` |
| Ubuntu / Debian | `.deb` |
| Fedora / openSUSE | `.rpm` |
| Any Linux | `.AppImage` |

The builds aren't code-signed yet, so the first launch shows a warning:

- **Windows:** SmartScreen says "Windows protected your PC". Click **More info**, then **Run anyway**.
- **macOS:** if it says the app "is damaged" or "can't be opened", run `xattr -cr "/Applications/Vitals Island.app"` once, then open it again.

To quit, use the **tray / menu-bar icon**, then **Quit Vitals Island**.

## What it reads

| Metric | Source | Notes |
|---|---|---|
| Disk | `sysinfo` | The system drive (`/` or `C:`) |
| RAM | `sysinfo` | |
| CPU temperature | `sysinfo` | On Windows this often needs admin rights, otherwise shows "n/a" |
| GPU usage, VRAM and temperature | NVIDIA: NVML (comes with the driver). AMD on Linux: `amdgpu` sysfs | Intel graphics, AMD on Windows and Apple GPUs show "n/a" for now |

On Linux the app runs through XWayland, because Wayland doesn't let apps place their own windows at the top of the screen or keep them on top.

## Build from source

You need [Rust](https://rustup.rs), Node.js, and the [Tauri system packages](https://tauri.app/start/prerequisites/) for your OS.

```sh
npm install
npm run tauri dev     # run it
npm run tauri build   # make an installer for this machine
```

## Make a release

```sh
git tag v0.1.0 && git push origin v0.1.0
```

GitHub Actions builds installers for all platforms and attaches them to a **draft** release. Review it on GitHub, then publish it.

## License

MIT
