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

- **Overview:** CPU, memory, GPU, network throughput, storage, and temperature readings where supported.
- **Hardware:** processor and graphics details, sensors, mounted filesystems, and per-core CPU usage.
- **Processes:** application icons; search by app name, PID, executable, command, or state; sorting; process details; memory mappings; open file descriptors; and confirmed SIGTERM to a process and its children.
- **Networking:** current IPv4/IPv6 TCP and UDP sockets, local and remote addresses, ports, and connection state.
- **History:** interactive resource charts and a session-lifetime list of desktop applications seen by ArchMon, with names, icons, and running/closed state. Application entries are matched from system, user, Flatpak, and Snap desktop files; PNG, ICO, and SVG icons are supported.
- **System:** distribution, kernel, machine, memory, graphics, and network-interface details.
- **About:** application and developer information.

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
| `src/monitor/connections.rs` | Parses Linux IPv4/IPv6 TCP and UDP socket tables from `/proc/net`. |
| `src/monitor/gpu.rs` | Reads supported GPU metrics from Linux drivers and available NVIDIA tools. |
| `src/monitor/sensors.rs` | Reads CPU temperature from Linux hardware-monitor interfaces. |
| `src/ui/mod.rs` | Defines navigation pages, shared components, and the visual theme. |
| `src/ui/dashboard.rs` | Renders the overview dashboard and live resource charts. |
| `src/ui/hardware.rs` | Displays processor, memory, graphics, and storage details. |
| `src/ui/processes.rs` | Renders and coordinates the process list and its controls. |
| `src/ui/Procssing/filter.rs` | Filters processes by name, PID, executable, command, or state, and sorts results. |
| `src/ui/Procssing/icons.rs` | Matches desktop applications and resolves, loads, and displays PNG, ICO, and SVG icons. |
| `src/ui/Procssing/dialogs.rs` | Renders process actions, properties, memory maps, and open-file dialogs. |
| `src/ui/Procssing/procfs.rs` | Reads and parses process memory maps and open file descriptors. |
| `src/ui/history.rs` | Displays historical resource charts and applications observed during the current session. |
| `src/ui/networking.rs` | Displays current TCP/UDP connections and endpoint details. |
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
