# Apex 0.2.8 beta 1

## Install (also over an older version)
Arch-based systems. Unzip, then:

    cd apex_v_0.2.8-beta.1
    bash install.sh

This replaces the installed Apex. Settings and clips stay. Restart Apex afterwards.

## Use
- Ctrl+K: command palette
- Open a clip: Cut (multi-cut), Effects (punch-in, slow-mo, freeze, timed text), then Export video
- Settings > Recording > Game profiles
- Stats is in the sidebar; voice history is at the bottom of Voice clipping
- Popup design needs quickshell; without it you get a normal system notification

## Remove
    bash uninstall.sh           keeps clips and settings
    bash uninstall.sh --purge   also removes settings, cache and the voice model; keeps clips

To go back to an older version, run its own `bash install.sh`.

## Publishing the beta
Push the code and the tag `v0.2.8-beta.1` first. `update.json` on main is what offers it to beta users, so it must not arrive before the tag.
