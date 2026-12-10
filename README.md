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
- 🧩 **All of MiroTalk in one place.** SFU, P2P, C2C, BRO, CME, LK and WEB.
- 🏠 **Self-hosting first.** Add your personal, company or public servers, as many as you like.
- 🔒 **Private by design.** No account, no telemetry, API keys in your OS keychain.
- 🖥️ **Feels native.** Global shortcut, launch at login, notifications, light and dark themes.

It does not replace any MiroTalk project. Each one keeps running as its own server, and
meetings open in your browser.

## Install

Download the latest installer from
[**Releases**](https://github.com/miroslavpejic85/mirotalk-desktop/releases/latest):

| Windows 10/11 | macOS 10.15+ | Linux |
| --- | --- | --- |
| `.msi` or `-setup.exe` | `.dmg` (Apple Silicon and Intel) | `.deb`, `.rpm` or `.AppImage` |

## Quick start

1. **Open** the app from the tray icon, or press `Ctrl/⌘+Shift+M`.
2. **Add your server** with *Add server…*, or keep the public demo servers to try it out.
3. **Click Create Meeting.** Copy the invite link or show its QR code for a phone to scan, then start.
   The phone must be able to reach the selected server.

## Documentation

📖 **[docs.mirotalk.com/mirotalk-desktop](https://docs.mirotalk.com/mirotalk-desktop/)**: all
features, supported MiroTalk products, self-hosted servers, configuration, Linux tray notes
and first-launch tips.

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
[docs/INTEGRATIONS.md](docs/INTEGRATIONS.md) lists the exact URLs used for each project,
with source references.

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
