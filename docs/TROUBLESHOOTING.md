# Troubleshooting

**"Cannot start gpu-screen-recorder" or "Recorder exited"**
Run `gpu-screen-recorder -w screen -f 60 -o ~/test.mp4` in a terminal and read the error. Check that the driver packages for your GPU are installed.

**The clip key does nothing**
Replay must be running. Global keybinds are Hyprland only. Another program or your Hyprland config may use the same key.

**"Hyprland refused the ... bind"**
Set a different key under Keybinds, or bind `apex save` yourself.

**Voice clipping does not hear you**
Run `apex listen`. Lines starting with `L` show the mic level. Check the microphone under Audio and try High sensitivity. The model is English.

**It clips when you did not ask**
Set sensitivity to Low and use a longer phrase. With voice clipping off, check your keybind: F8 alone saves a clip.

**"No speech model"**
Press Install missing parts, or run `bash install.sh`.

**No sound in clips**
Choose the desktop and microphone devices under Audio, then restart replay.

**Screenshot fails**
Check that `grim` is installed and works on your compositor.

**Copy does not paste**
Install `wl-clipboard`.

**Discord shows nothing**
Start the desktop app (Vesktop needs Rich Presence enabled) and run `apex discord`.

## Reporting a bug
Open a GitHub issue with your distribution, compositor, GPU, Apex version, steps to reproduce and the terminal output of `apex`. Remove anything private first.
