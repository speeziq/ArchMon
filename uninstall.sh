#!/usr/bin/env bash
set -euo pipefail

if [[ $EUID -eq 0 ]]; then
    printf 'Run this script as your regular user; it uses sudo only for removal.\n' >&2
    exit 1
fi

if ! command -v sudo >/dev/null 2>&1; then
    printf 'sudo is required to remove ArchMon from /usr.\n' >&2
    exit 1
fi

sudo -v
sudo rm -f -- \
    /usr/bin/archmon \
    /usr/share/applications/archmon.desktop \
    /usr/share/icons/hicolor/scalable/apps/systeam-monitor.svg

if command -v update-desktop-database >/dev/null 2>&1; then
    sudo update-desktop-database /usr/share/applications
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    sudo gtk-update-icon-cache -q -f /usr/share/icons/hicolor
fi

printf 'ArchMon has been removed.\n'
