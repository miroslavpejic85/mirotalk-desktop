# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.2.0] - 2026-12-10

### Added

- Show a locally generated invite QR code when creating a meeting, for joining from a phone.

### Fixed

- Removed the literal `null` shown under the service description when adding a Custom service.
- Custom services no longer show a Documentation link pointing to unrelated MiroTalk docs.

## [0.1.1] - 2026-12-09

### Changed

- User documentation moved to [docs.mirotalk.com](https://docs.mirotalk.com/mirotalk-desktop/);
  the README keeps install, quick start and development notes.
- Updated CME, WEB, LK and app documentation links to their current pages.
- Updated the Tauri CLI dependency to 2.13.0.

### Fixed

- Removed the literal `null` shown in the API-key editor when adding a CME server.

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
- Server management for MiroTalk SFU, P2P, C2C, BRO, CME, LK, WEB and custom services:
  - multiple instances of each;
  - online/offline status;
  - reordering and a default server.
- CME "Who is online" with one-click calls (uses the server API key, stored in the OS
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
