#!/usr/bin/env bash
set -euo pipefail

project_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
destdir="${DESTDIR:-}"

if [[ ! -f "$project_dir/assets/systeam-monitor.svg" ]]; then
    printf 'Missing application icon: %s\n' "$project_dir/assets/systeam-monitor.svg" >&2
    exit 1
fi

if ! command -v cargo >/dev/null 2>&1; then
    printf 'Rust/Cargo is required. Install it with: sudo pacman -S rust\n' >&2
    exit 1
fi

if ! command -v xdg-open >/dev/null 2>&1; then
    printf 'xdg-open is required. Install it with: sudo pacman -S xdg-utils\n' >&2
    exit 1
fi

if [[ -z "$destdir" && $EUID -eq 0 ]]; then
    printf 'Run this script as your regular user; it only uses sudo for system installation.\n' >&2
    exit 1
fi

cargo build --locked --manifest-path "$project_dir/Cargo.toml" --release

if [[ -z "$destdir" ]]; then
    if ! command -v sudo >/dev/null 2>&1; then
        printf 'sudo is required to install ArchMon under /usr.\n' >&2
        exit 1
    fi
    sudo -v
fi

install_file() {
    local mode="$1"
    local source="$2"
    local destination="$3"
    if [[ -n "$destdir" ]]; then
        install -D -m "$mode" "$source" "$destdir$destination"
    else
        sudo install -D -m "$mode" "$source" "$destination"
    fi
}

install_file 755 \
    "$project_dir/target/release/archmon" \
    /usr/bin/archmon
install_file 644 \
    "$project_dir/assets/archmon.desktop" \
    /usr/share/applications/archmon.desktop
install_file 644 \
    "$project_dir/assets/systeam-monitor.svg" \
    /usr/share/icons/hicolor/scalable/apps/systeam-monitor.svg

if [[ -z "$destdir" ]] && command -v update-desktop-database >/dev/null 2>&1; then
    sudo update-desktop-database /usr/share/applications
fi
if [[ -z "$destdir" ]] && command -v gtk-update-icon-cache >/dev/null 2>&1; then
    sudo gtk-update-icon-cache -q -f /usr/share/icons/hicolor
fi

if [[ -n "$destdir" ]]; then
    printf 'ArchMon staged under %s\n' "$destdir/usr"
else
    printf 'ArchMon is installed. Launch it from your application menu or run: archmon\n'
fi
