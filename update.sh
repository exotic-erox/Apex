#!/usr/bin/env bash
# Run by Apex: fetch one tagged release into Apex's own copy of the source, then install it.
set -euo pipefail
trap 'echo; read -rp "Press Enter to close" _ || true' EXIT
tag=${1:?usage: update.sh vX.Y.Z}
data="$HOME/.local/share/apex"; src="$data/src"; bin="$HOME/.cargo/bin/apex"
command -v git >/dev/null || sudo pacman -S --needed git
mkdir -p "$data"
[ -d "$src/.git" ] || { rm -rf "$src"; git clone https://github.com/exotic-erox/apex.git "$src"; }
git -C "$src" fetch --force --tags origin
git -C "$src" checkout --force --detach "refs/tags/$tag"
cp "$bin" "$data/apex.previous"
APEX_UPDATE=1 bash "$src/install.sh"
if ! "$bin" version >/dev/null; then
  cp "$data/apex.previous" "$bin.new" && mv "$bin.new" "$bin"
  echo "The new version did not start. Your old version is back."
  exit 1
fi
echo "Updated to $tag. Press Restart in Apex."
