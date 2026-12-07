<div align="center">

<img src="packaging/windows/app-icon.svg" alt="ullage-win logo" width="128">

# ullage-win

A floating Windows window that shows the subscription usage of every account your [ullage](https://github.com/dualface/ullage-cli) daemon knows.

</div>

[![ullage-win - Floating Windows Widget for AI Quotas](docs/star-please.png)](https://github.com/dualface/ullage-win)

## Requirements

- Windows 10 or 11, x86-64.
- The ullage daemon, installed and running (`ullage daemon install`).

## Install

Download `ullage-win-x86_64-setup.exe` from the
[Releases](https://github.com/dualface/ullage-win/releases) page and run it. No
administrator rights are needed. Windows SmartScreen may warn, because the
installer is not signed.

To uninstall, use Settings > Apps > Installed apps > Ullage Window.

## Use

The window opens at the top right of the screen, with an icon in the
notification area.

| Action | What it does |
| --- | --- |
| Left click the tray icon, or `Win+Alt+U` | Show or hide the window |
| Right click the tray icon or the window, or click `...` | Open the menu |
| Drag the title bar or blank space | Move the window |
| Mouse wheel | Scroll |

From the menu you can change the layout (two columns, one card per row, or a
compact strip), text size, opacity, always on top, click-through and start at
sign-in, refresh now, or quit. While click-through is on, turn it off from the
tray menu.

## A daemon on another host

1. On the other host, turn on the HTTP API in the ullage config
   (`http.enabled`) and run `ullage device pair` to get a pairing code.
2. Here, choose `Connection` > `Pair...` in the menu, type the daemon's
   `<host>:<port>` and the code, and press `Pair`.

Use `Connection` > `Local daemon` to switch back, and `Forget remote daemon` to
remove the pairing. Prefer a Tailscale address: on other networks the traffic
is not encrypted.
See [docs/remote-daemon.md](docs/remote-daemon.md) for the details.

## License

MIT. See [LICENSE](LICENSE).

---

## Author & More Projects

Created by **dualface** — [Homepage](https://dualface.dev/) | [X (@dualface)](https://x.com/dualface) | [Email](mailto:dualface@gmail.com)

- [QuickTUI](https://quicktui.ai/): a full terminal for any coding agent, on your phone. Self-hosted, direct connection. Free for a single host.
- [Kander](https://github.com/dualface/kander): strict rule-driven multi-agent kanban orchestration with built-in independent review and delivery gates.
- [Ullage](https://github.com/dualface/ullage-cli): a local daemon and CLI that shows subscription usage for Claude, ChatGPT, Grok, Cursor, and more.
- [craft-skills](https://github.com/dualface/craft-skills): pure-text operational Agent Skills for catching silent engineering bugs, sharpening interface copy, and elevating UI craft.
- [ste-zh](https://github.com/dualface/ste-zh): an agent skill that makes agents report results in Simplified Chinese by ASD-STE100 principles: conclusion first, fixed status words, explicit verification state.
- [ste-zht](https://github.com/dualface/ste-zht): Traditional Chinese (繁體中文) edition of the ASD-STE100 agent reporting skill.
- [ask-user-question](https://github.com/dualface/ask-user-question): an agent skill that makes agents ask you to decide through their structured question tool, with a numbered text format as the fallback.
