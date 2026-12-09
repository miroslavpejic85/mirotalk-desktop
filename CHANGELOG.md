# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.1.0] - 2026-12-09

### Added

- Tray app with a compact popup:
  - popup placed next to the tray icon;
  - hides when you click outside it;
  - closing the window keeps the app running in the tray;
  - tray menu with an instant meeting option.
- Create a meeting on any MiroTalk server: generated or custom room, mic/camera defaults,
  copy or email the invite link.
- Join a meeting from any link or from a room name on a chosen server.
- Recent meetings with rejoin, copy and remove.
- Server management for MiroTalk SFU, P2P, C2C, BRO, Call-me, LK, WEB and custom services:
  - multiple instances of each;
  - online/offline status;
  - reordering and a default server.
- Call-me "Who is online" with one-click calls (uses the server API key, stored in the OS
  keychain).
- Quick links to web pages, app links (`zoommtg:`, `msteams:`…) and installed apps.
- Settings:
  - theme;
  - display name;
  - default server;
  - mic/camera defaults;
  - launch at login;
  - global shortcut;
  - hide on blur;
  - notifications;
  - status-check mode.
- Strict URL validation, minimal Tauri capabilities, strict CSP, atomic config storage.
- CI (tests, clippy, rustfmt on Windows/macOS/Linux) and a release workflow that builds
  installers for every platform.
