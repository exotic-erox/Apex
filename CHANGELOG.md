# Changelog

This project follows [Semantic Versioning](https://semver.org).

## [0.2.8-beta.1]
### Added
- Game profiles, command palette (Ctrl+K), stats page and voice history
- Multi-cut, punch-in, slow-mo, freeze frame and timed text in the editor
- Apex signature on exported videos and GIFs (can be turned off)
- Clips named by game, date and time; hover preview; low disk warning

### Changed
- New faceted layout, Barlow and Chakra Petch fonts, new popup and editor
- Voice trigger needs 90 to 97% certainty and passes a second check; claps must be short and sharp
- Discord activity shows the game, session clip count and a Get Apex button

### Fixed
- One unreadable file no longer stops new thumbnails from loading
- Game detection and library scans no longer stall the interface

## [0.2.2]
### Added
- In-app updates with stable and beta channels, staged rollout and undo
- Right-click a clip to favorite it, shrink it to 10 MB, copy its path or restore it from trash
- Favorite star on clip thumbnails
- Clip only the last 10, 30 or 60 seconds (Alt + F10 / F11 / F12, and buttons while replay runs)
- Select several clips to merge, favorite or trash them together
- Top and bottom captions on exported clips and GIFs, shrunk to fit the width

### Changed
- Faceted icons now match what each sidebar item, settings card and menu entry does

### Fixed
- Exporting the same range twice no longer fails; the new file gets a number
- A failed export now says why

## [0.2.0]
First public release, for Linux.

### Added
- Instant replay and long recording with bookmarks
- Voice phrase and clap triggers
- Clip editor with GIF, MP3 and 10 MB export
- Screenshot editor and clip library
- Global keybinds on Hyprland
- Guest mode, or link Discord to show your name and picture
- Activity status through the Discord desktop app
- Open at login, interface size, automatic cleanup, auto-copy and crash restart
