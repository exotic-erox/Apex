# Apex

A game clipper for Linux. It keeps the last stretch of your game in memory, and you save it with a key when something good happens. You can also save by voice or by clapping.

It comes with a trim editor, a screenshot tool and a library for your clips. You can save just the last 10, 30 or 60 seconds, add captions to clips and GIFs, and merge several clips into a montage. Recording is done by [gpu-screen-recorder](https://git.dec05eba.com/gpu-screen-recorder).

This is the first release, so some things will break. Please open an issue when they do.

![Welcome screen](docs/screenshots/welcome.png)

| Settings | Voice clipping |
|---|---|
| ![General settings](docs/screenshots/settings.png) | ![Voice clipping](docs/screenshots/voice.png) |

## Install

You need Arch Linux (or a distro based on it), PipeWire, and a GPU that gpu-screen-recorder supports. Global keys need Hyprland.

```
git clone https://github.com/exotic-erox/apex.git
cd apex
bash install.sh
```

Open Apex, press **Start replay**, play, and press **F8** to save a clip.

## Keys

| Key | What it does |
|---|---|
| F8 | Save a clip |
| Alt + F8 | Start or stop replay |
| Alt + F7 | Start or stop recording |
| Alt + F9 | Bookmark while recording |
| F7 | Screenshot |
| Alt + F10 / F11 / F12 | Clip the last 10 / 30 / 60 seconds |

You can change them inside the app. The rest are listed in [usage](docs/USAGE.md).

## More

- [Install, update and remove](docs/INSTALL.md)
- [Usage](docs/USAGE.md)
- [Discord](docs/DISCORD.md)
- [Troubleshooting](docs/TROUBLESHOOTING.md)
- [Changelog](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md)
- [Security and privacy](SECURITY.md)

## License

Copyright (C) 2026 Erox. Released under [GPL-3.0](LICENSE). Bundled and third-party software is listed in [THIRD_PARTY.md](THIRD_PARTY.md).

Apex has no connection to Electronic Arts or Apex Legends.