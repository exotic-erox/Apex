# Security and privacy

## Supported versions
Only the latest release gets fixes.

## Reporting a vulnerability
Please do not open a public issue. Use **Security > Report a vulnerability** on the GitHub repository. Include the version, steps to reproduce and the impact. You should get a reply within 7 days.

## Your data
- If you link Discord, login tokens are stored in `~/.config/apex/account.json`, readable only by you. See [docs/DISCORD.md](docs/DISCORD.md).
- Clips, screenshots and settings stay on your computer. Apex does not collect usage data.
- Apex asks GitHub for the newest version when it opens and every 6 hours. Turn this off under General > Updates. Updates build and run code from this repository.
- Voice recognition runs on your computer. Apex does not save microphone audio for voice triggers.
- **Discord activity is on by default.** It sends what you are doing in Apex, and the game name and picture, to your local Discord app. Turn it off under Privacy.
- Game pictures for that activity are links to Steam and Google's favicon service.
- Installation downloads packages from your distribution, Rust crates from crates.io and the speech model from alphacephei.com.
