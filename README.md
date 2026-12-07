<p align="center">
  <img src="assets/archmon-banner.svg" alt="ArchMon system monitor banner" width="100%">
</p>

<p align="center">
  <strong>A native, real-time system monitor built with Rust for Arch Linux.</strong><br>
  Live hardware readings, process tools, and resource history in one desktop dashboard.
</p>

<p align="center">
  <img alt="Built with Rust" src="https://img.shields.io/badge/Rust-000000?style=flat-square&logo=rust&logoColor=white">
  <img alt="Arch Linux" src="https://img.shields.io/badge/Arch_Linux-1793D1?style=flat-square&logo=archlinux&logoColor=white">
  <img alt="GUI: egui" src="https://img.shields.io/badge/GUI-egui%200.29-6559C6?style=flat-square">
  <img alt="MIT License" src="https://img.shields.io/badge/License-MIT-3DA639?style=flat-square">
</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="#install-on-arch-linux">Install</a> ·
  <a href="#project-structure">Project structure</a> ·
  <a href="#about">About</a> ·
  <a href="#license">License</a>
</p>

## Features

- **Overview:** CPU, memory, GPU, network, storage, and temperature readings where supported.
- **Hardware:** processor and graphics details, sensors, mounted filesystems, and per-core CPU usage.
- **Processes:** filter and sort processes, inspect properties and memory mappings, view open file descriptors, and send SIGTERM after confirmation.
- **History:** interactive resource charts with zoom, pan, and hover inspection.
- **System:** distribution, kernel, machine, memory, graphics, and network-interface details.
- **About:** application and developer information.

<img width="1920" height="1048" alt="archmon-screenshot" src="https://github.com/user-attachments/assets/1ca617fb-5074-4104-b8b4-c901c54543cc" />


GPU readings depend on the driver. AMD/Intel data is read from Linux DRM sysfs; NVIDIA details use `nvidia-smi` when installed. Unsupported readings are shown as unavailable. Linux permissions may restrict access to another user's process details.

## Install on Arch Linux

Install the build and runtime dependencies:

```bash
sudo pacman -S --needed rust base-devel pkgconf libxkbcommon wayland xdg-utils
```

From the project directory, run the installer as your regular user:

```bash
bash install.sh
```

It builds the release version, then installs the `archmon` command, application-menu entry, and icon system-wide. It uses `sudo` only to copy files under `/usr`. Launch ArchMon from your application menu or run `archmon`.

To uninstall:

```bash
bash uninstall.sh
```

## Build and test

```bash
cargo run --release
cargo test
cargo build --release
```

## Interesting implementation

`sysinfo` can report a process's CPU use relative to one core, so a busy process may exceed 100% on a multi-core system. ArchMon normalizes it against the number of logical CPUs:

```rust
(cpu_usage / logical_cpus as f32).clamp(0.0, 100.0)
```

For example, `48%` reported on a 16-logical-CPU machine becomes `3%` of the total CPU capacity. The implementation is in [`normalize_process_cpu`](src/monitor/mod.rs#L217).

## Project structure

| File | Purpose |
| --- | --- |
| `src/main.rs` | Starts the native window and configures its initial size and title. |
| `src/app.rs` | Owns application state, navigation, custom title bar, and page routing. |
| `src/monitor/mod.rs` | Samples CPU, memory, disks, network, processes, and historical data. |
| `src/monitor/gpu.rs` | Reads supported GPU metrics from Linux drivers and available NVIDIA tools. |
| `src/monitor/sensors.rs` | Reads CPU temperature from Linux hardware-monitor interfaces. |
| `src/ui/mod.rs` | Defines navigation pages, shared components, and the visual theme. |
| `src/ui/dashboard.rs` | Renders the overview dashboard and live resource charts. |
| `src/ui/hardware.rs` | Displays processor, memory, graphics, and storage details. |
| `src/ui/processes.rs` | Implements process search, sorting, inspection, and termination actions. |
| `src/ui/history.rs` | Displays historical resource charts. |
| `src/ui/system.rs` | Shows operating-system and machine information. |
| `src/ui/about.rs` | Shows application and developer details. |
| `src/ui/charts.rs` | Shared interactive chart helpers. |
| `assets/archmon.desktop` | Linux application-menu entry. |
| `assets/systeam-monitor.svg` | ArchMon application icon. |
| `assets/archmon-banner.svg` | README project banner. |
| `install.sh` / `uninstall.sh` | System-wide installation and removal scripts. |
| `Cargo.toml` / `Cargo.lock` | Rust package configuration and locked dependencies. |
| `LICENSE` | MIT license. |

## About

- **Developer:** Speeziq
- **GitHub:** [github.com/speeziq](https://github.com/speeziq)
- **Discord:** `speeziq`
- **Version:** `0.1.0`

## License

ArchMon is released under the [MIT License](LICENSE).
