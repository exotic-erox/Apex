# Usage

## Clips and recordings
- **Replay:** press Start replay. Apex keeps the last N seconds and saves them only when you ask.
- **Long recording:** records everything until you press Stop. Bookmark moments as you go.
- **Editing:** click a clip, drag the green handles, then use the Export tab. Top and bottom captions there apply to video and GIF exports.
- **Several at once:** Ctrl+click clips to merge, favorite or trash them together.

## Global keybinds (Hyprland)
| Action | Default |
|---|---|
| Save clip | F8 |
| Start or stop recording | Alt + F7 |
| Start or stop replay | Alt + F8 |
| Screenshot | F7 |
| Bookmark recording | Alt + F9 |
| Clip the last 10 / 30 / 60 seconds | Alt + F10 / F11 / F12 |

Change them under **Keybinds**. Apex registers them when it opens; if you reload Hyprland, reopen Apex.
Recording, replay and bookmark keys need Apex to be running.

On other compositors, bind these commands yourself: `apex save`, `apex save10`, `apex save30`, `apex save60`, `apex record`, `apex replay`, `apex bookmark`, `apex shot`.

## Keys inside Apex
| Keys | Action |
|---|---|
| Ctrl + F | Search |
| Ctrl + L | Open the latest clip |
| Ctrl + B | Fold the sidebar |
| Space | Play or pause |
| I / O | Set trim start / end |
| Left / Right | Step one frame |

## Screenshot editor
| Keys | Action |
|---|---|
| V P M L | Crop, pen, marker, line |
| A B O F H | Arrow, box, oval, fill, blur |
| Ctrl + Z / Ctrl + Y | Undo / redo |
| Ctrl + C | Copy |
| Enter | Save |
| Esc | Close |

Use **Fill**, not Blur, to hide passwords or other secrets.

## Voice clipping
Turn it on under **Voice clipping**, with replay running. Say "Apex, clip that", or choose the clap trigger and clap twice.
Use phrases of three words or more. High sensitivity accepts a less certain match; Low is strictest.

## Commands
    apex                 open the app
    apex save            save the replay
    apex shot [seconds]  take a screenshot
    apex edit FILE.png   edit a picture
    apex listen          run the voice listener and show its errors
    apex discord         test the Discord connection