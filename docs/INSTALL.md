# Install, update and remove

## Install
    git clone https://github.com/exotic-erox/apex.git
    cd apex
    bash install.sh

The script:
1. installs the needed packages with `sudo pacman` (you see and approve the list);
2. downloads the offline speech model `vosk-model-small-en-us-0.15` (about 40 MB, 70 MB unpacked);
3. builds Apex with Cargo (Rust 1.85 or newer);
4. adds the binary, icon and launcher entry under your home folder.

If you use rustup, check `rustc --version` and run `rustup update` if it is older than 1.85.

## Update
Apex tells you when a new version is ready. Open **Settings > General > Updates** and press **Update**. A terminal shows the progress and asks for your password if new packages are needed.

Package installs update through the package manager instead.

## Remove
    bash uninstall.sh            # keeps clips, settings and the speech model
    bash uninstall.sh --purge    # also removes settings, cache and the speech model

Clips are never deleted. System packages stay installed.

## Where files go
| What | Where |
|---|---|
| Program | `~/.cargo/bin/apex` |
| Clips, screenshots, GIFs, notes | `~/Videos/Apex/` (changeable in Storage) |
| Trash | `.trash` inside the clips folder |
| Settings | `~/.config/apex/` |
| Speech model | `~/.local/share/apex/model` |
| Cache | `~/.cache/apex/` |
