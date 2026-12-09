<div align="center">

# MiroTalk Desktop

**Simple. Click. Meet.**

A tiny tray app to start or join meetings on **your own** MiroTalk servers in seconds.

[![License: AGPL-3.0](https://img.shields.io/badge/license-AGPL--3.0-blue)](LICENSE)
![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey)
![Built with Tauri 2](https://img.shields.io/badge/built%20with-Tauri%202-24C8DB)

![MiroTalk Desktop: the tray popup with MiroTalk services and quick links, the Create meeting view and Recent meetings](docs/images/hero.png)

</div>

## Why MiroTalk Desktop?

- 🪶 **Tiny and fast.** About 6 MB on macOS, starts in the tray, no bundled browser.
- ⚡ **One click to meet.** Create, join or rejoin a meeting from a compact popup.
- 🧩 **All of MiroTalk in one place.** SFU, P2P, C2C, BRO, Call-me, LK and WEB.
- 🏠 **Self-hosting first.** Add your personal, company or public servers, as many as you like.
- 🔒 **Private by design.** No account, no telemetry, API keys in your OS keychain.
- 🖥️ **Feels native.** Global shortcut, launch at login, notifications, light and dark themes.

It does not replace any MiroTalk project. Each one keeps running as its own server, and
meetings open in your browser.

## Install

Download the latest installer from
[**Releases**](https://github.com/miroslavpejic85/mirotalk-desktop/releases):

| Windows 10/11 | macOS 10.15+ | Linux |
| --- | --- | --- |
| `.msi` or `-setup.exe` | `.dmg` (Apple Silicon and Intel) | `.deb`, `.rpm` or `.AppImage` |

<details>
<summary>Linux tray notes</summary>

- The tray needs an AppIndicator-capable desktop. On GNOME, install the
  *AppIndicator and KStatusNotifierItem Support* extension.
- The Linux tray icon has no click event: use the tray **menu** → *Open MiroTalk Desktop*,
  or the global shortcut.

</details>

## Quick start

1. **Open** the app from the tray icon, or press `Ctrl/⌘+Shift+M`.
2. **Add your server** with *Add server…*, or keep the public demo servers to try it out.
3. **Click Create Meeting.** Copy the invite link and start. That's it.

<details>
<summary><b>All features</b></summary>

- **Tray popup.** Click the tray icon for a compact popup. Closing it keeps the app running;
  quit from the tray menu.
- **Create meeting.** Pick a server, keep the unguessable room or rename it, set mic/camera,
  then copy or email the invite link and start.
- **Instant meeting** from the tray menu, on your default server. The invite link is copied
  to your clipboard automatically.
- **Join meeting.** Paste any meeting link (opened exactly as shared, including passwords or
  encryption keys) or type a room name and pick a server.
- **Recent meetings.** Rejoin, copy the invite link, or remove entries. Only clean invite
  links are stored, never your name.
- **Servers.** Any number of instances of each service, with online/offline status, an Open
  button, reordering and a default server.
- **Who is online (Call-me).** With the server's API key, see who is online and call them in
  one click.
- **Quick links.** Google Meet, Zoom, Teams or any URL, app links like `zoommtg:` and
  `msteams:`, or installed applications.
- **Desktop integration.** Notifications, launch at login (starts hidden in the tray),
  configurable global shortcut, single instance, light/dark/system themes.
- **Privacy.** No account, no telemetry. Network requests only go to servers you add, and only
  for the status checks you choose.

</details>

<details>
<summary><b>Supported services</b></summary>

| Service | Create / join | Status check | Extra |
| --- | --- | --- | --- |
| [MiroTalk SFU](https://github.com/miroslavpejic85/mirotalksfu) | ✅ name, mic, camera | `/stats` | |
| [MiroTalk P2P](https://github.com/miroslavpejic85/mirotalk) | ✅ name, mic, camera | `/stats` | |
| [MiroTalk C2C](https://github.com/miroslavpejic85/mirotalkc2c) | ✅ name | `/` | |
| [MiroTalk BRO](https://github.com/miroslavpejic85/mirotalkbro) | ✅ broadcast + viewer link | `/api/v1/config` | |
| [MiroTalk Call-me](https://github.com/miroslavpejic85/call-me) | ✅ room | `/` | Who is online (API key) |
| [MiroTalk LK](https://github.com/miroslavpejic85/mirotalk-lk) | ✅ name, mic, camera | `/healthz` | |
| [MiroTalk WEB](https://github.com/miroslavpejic85/mirotalkwebrtc) | open | `/` | |
| Custom | open | `/` | |

See [docs/INTEGRATIONS.md](docs/INTEGRATIONS.md) for the exact URLs and source references,
and for what a future unified messenger (contacts, presence, chat) would need on the backend.

</details>

<details>
<summary><b>Configuration and self-hosting</b></summary>

Everything is configurable in the app (⚙). Settings are stored as JSON in the OS config
directory:

| OS | Path |
| --- | --- |
| Windows | `%APPDATA%\com.mirotalk.desktop\config.json` |
| macOS | `~/Library/Application Support/com.mirotalk.desktop/config.json` |
| Linux | `~/.config/com.mirotalk.desktop/config.json` |

The file never contains secrets. Invalid entries are dropped on load. If the file is
corrupt, it is kept as `config.json.corrupt` and the app starts with defaults.

**Self-hosting.** Use *Add server…* and enter your server URL, for example
`https://meet.example.com`. HTTPS is required, except for `http://localhost`, because
browsers block camera and microphone on plain HTTP. Sub-path deployments such as
`https://example.com/sfu` are supported.

</details>

<details>
<summary><b>Development</b></summary>

Prerequisites: [Rust](https://rustup.rs) (1.82+), Node.js 18+, and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS. On Linux you
also need `libdbus-1-dev` for the keychain.

```bash
npm install            # Tauri CLI only - the frontend has no npm dependencies
npm run dev            # run the app in development mode (serves src/ directly)
npm test               # Rust unit tests (URL safety, link builders, config, placement)
npm run lint           # clippy + rustfmt check
npm run build          # build installers for the current OS
npm run icons          # regenerate icons from assets/*.svg
```

Project layout:

```
src/            popup UI (HTML, CSS, ES modules - shipped as is)
src-tauri/      Rust core: tray, window, commands, URL safety, storage, network
docs/           architecture and integration notes
assets/         icon sources (SVG)
```

Read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) before contributing. It explains the
module boundaries and how to add a new MiroTalk project.

**Releases.** Pushing a tag like `v0.1.0` runs
[`.github/workflows/release.yml`](.github/workflows/release.yml). It builds Windows, macOS
(arm64 + x64) and Linux packages into a draft GitHub release. macOS code signing is
optional: add the Apple secrets listed in the workflow to enable it. See
[docs/RELEASING.md](docs/RELEASING.md) for the step-by-step commands.

</details>

## License

[AGPL-3.0](LICENSE), like the other MiroTalk projects.

<div align="center">

**If MiroTalk Desktop saves you a few clicks, please give it a ⭐. It helps others find it!**

</div>
