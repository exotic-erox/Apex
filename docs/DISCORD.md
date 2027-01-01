# Discord

## Activity
With the Discord desktop app open, Apex shows what you are doing on your profile. No account link is needed. Discord in a web browser cannot receive this. Turn it off under **Privacy**.

## Linking your account (optional)
Click **Link Discord** on the first screen or under **General**, then approve in your browser. Apex shows your picture, display name and username. It asks only for your basic profile.

The picture is cached in `~/.cache/apex/` and downloaded again only when you change it.
Unlink under **General**, or in Discord under Authorized Apps.

## For forks and maintainers
In the [Discord Developer Portal](https://discord.com/developers/applications), open the application whose ID is `APP_ID` in `src/discord.rs`:
1. **OAuth2:** add the redirect `http://127.0.0.1:53682/callback` and turn on **Public Client**.
2. **Rich Presence > Art Assets:** upload an image named `apex`.

Never put a client secret or bot token in the app.
