# ArchMon

ArchMon is a native Rust desktop system monitor designed for Arch Linux. It brings live hardware readings, process activity, and resource history together in one dashboard. System data is collected locally from Linux interfaces and available hardware drivers.

## Features

- **Overview:** live CPU, memory, GPU, network, storage, and temperature readings where supported.
- **Hardware:** CPU and GPU details, sensor readings, and mounted storage.
- **Processes:** filter and sort processes, inspect properties and memory mappings, and view open file descriptors. Process termination sends SIGTERM after confirmation.
- **History:** interactive resource charts with zoom, pan, and hover inspection.
- **System:** distribution, kernel, machine, memory, graphics, and network-interface details.
- **About:** application and developer information.

GPU readings depend on the driver: AMD/Intel data is read from Linux DRM sysfs, while NVIDIA details use `nvidia-smi` when installed. Unsupported readings are shown as unavailable. Access to another user's process details may be restricted by Linux permissions.

## Install on Arch Linux

Install the build and runtime dependencies:

```bash
sudo pacman -S --needed rust base-devel pkgconf libxkbcommon wayland xdg-utils
```

From the project directory, run the installer as your regular user:

```bash
bash install.sh
```

The installer builds the release version, then installs the `archmon` command, application-menu entry, and `assets/systeam-monitor.svg` icon system-wide. It uses `sudo` only to copy files under `/usr`. Launch ArchMon from the application menu or run `archmon`.

To remove ArchMon:

```bash
bash uninstall.sh
```

## Build and test

```bash
cargo run --release
cargo test
cargo build --release
```

## Project layout

- `src/` — application, system monitoring, and GUI pages
- `assets/archmon.desktop` — Linux application-menu entry
- `assets/systeam-monitor.svg` — application icon
- `install.sh` / `uninstall.sh` — system-wide installation and removal

## Credits
- **Developer:** Speeziq
- **GitHub:** [github.com/speeziq](https://github.com/speeziq)
- **Discord:** `speeziq`
- **Version:** `0.1.0`

## License

ArchMon is released under the [MIT License](./LICENSE).
