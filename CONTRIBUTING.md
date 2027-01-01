# Contributing

Bug reports and fixes are welcome. The [Code of Conduct](CODE_OF_CONDUCT.md) applies here.

## Before you start
Check the open issues. If the change is big, open one before you write the code.

## Build and test
    sudo pacman -S --needed rust vosk-api gpu-screen-recorder ffmpeg libpulse
    cargo build
    cargo test

Voice also needs the speech model (`bash install.sh` fetches it). To build without voice: `cargo build --no-default-features`.

## Pull requests
- Keep each one to a single change.
- Run `cargo test` and try the change in the app.
- For UI changes, add screenshots at a small and a large window size.
- Add a line to the changelog for anything users will notice.
- No decorative or banner comments.

By contributing, you agree that your work is licensed under GPL-3.0-only.
