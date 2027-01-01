#!/usr/bin/env bash
# Run from the source folder to install Apex; the app also runs this to repair a setup.
set -euo pipefail
[ -n "${APEX_UPDATE:-}" ] || trap 'echo; read -rp "Press Enter to close" _ || true' EXIT
command -v pacman >/dev/null || { echo "Apex setup supports Arch-based systems only."; exit 1; }
pkgs=(gpu-screen-recorder ffmpeg libnotify xdg-utils pipewire libpulse vosk-api curl unzip zenity grim wl-clipboard git)
command -v qs >/dev/null || pkgs+=(quickshell)
command -v cargo >/dev/null || pkgs+=(rust)
for v in /sys/class/drm/card*/device/vendor; do
  case "$(cat "$v" 2>/dev/null || true)" in
    0x8086) pkgs+=(intel-media-driver) ;;
    0x1002) pkgs+=(mesa) ;;
    0x10de) pkgs+=(nvidia-utils) ;;
  esac
done
# ask for a password only when something is actually missing
pacman -T "${pkgs[@]}" >/dev/null || sudo pacman -S --needed "${pkgs[@]}"
data="$HOME/.local/share/apex"
if [ ! -d "$data/model" ]; then
  name=vosk-model-small-en-us-0.15
  mkdir -p "$data"; tmp=$(mktemp -d)
  curl -fL "https://alphacephei.com/vosk/models/$name.zip" -o "$tmp/m.zip"
  unzip -q "$tmp/m.zip" -d "$tmp"; mv "$tmp/$name" "$data/model"; rm -rf "$tmp"
fi
src=$(dirname "$(readlink -f "$0")")
if [ -f "$src/Cargo.toml" ]; then
  cargo install --locked --path "$src" --force
  install -Dm644 "$src/apex.png" "$HOME/.local/share/icons/hicolor/256x256/apps/apex.png"
  install -d "$HOME/.local/share/applications"
  sed -e "s|^Exec=.*|Exec=$HOME/.cargo/bin/apex|" -e "s|^Icon=.*|Icon=$HOME/.local/share/icons/hicolor/256x256/apps/apex.png|" "$src/apex.desktop" > "$HOME/.local/share/applications/apex.desktop"
fi
echo "Apex is ready. Restart it if it is open."
