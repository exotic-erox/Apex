#!/usr/bin/env bash
set -u
pkill -x apex
pkill -INT -f gpu-screen-recorder.*Videos/Apex
cargo uninstall apex
rm -f "$HOME/.local/share/applications/apex.desktop" "$HOME/.local/share/icons/hicolor/256x256/apps/apex.png"
if [ "${1:-}" = "--purge" ]; then rm -rf "$HOME/.config/apex" "$HOME/.local/share/apex" "$HOME/.cache/apex"; fi
echo "Apex removed. Your clips were kept."
