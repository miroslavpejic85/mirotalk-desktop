# Architecture

MiroTalk Desktop is a **launcher and companion**, not a meeting client. Each MiroTalk
project keeps running as its own independent server; the desktop app only knows how to
reach them. Meetings run in the user's browser, which keeps the app small and means every
MiroTalk feature works the same as on the web.

```
┌───────────────────────── MiroTalk Desktop (Tauri 2) ─────────────────────────┐
│                                                                              │
│  Webview popup (src/)                Rust core (src-tauri/src/)              │
│  plain ES modules, no framework      ┌───────────┐  ┌──────────┐             │
│  ┌──────────┐   IPC commands  ──────▶│ commands  │─▶│ actions  │─▶ opener,   │
│  │ views/*  │◀── events: config- ────│ (validate)│  │          │   clipboard,│
│  │ main.js  │    changed, status,    └─────┬─────┘  └────┬─────┘   notify    │
│  └──────────┘    navigate                  │             │                   │
│                                 ┌──────────▼──┐ ┌────────▼───┐ ┌──────────┐  │
│                                 │ urls        │ │ net        │ │ store /  │  │
│                                 │ (validation,│ │ (probes,   │ │ secrets  │  │
│                                 │  link build)│ │  Call-me)  │ │          │  │
│                                 └─────────────┘ └────────────┘ └──────────┘  │
│  tray / window / global shortcut / autostart / single instance               │
└──────────────────────────────────────────────────────────────────────────────┘
          │ opens direct-join URLs in the browser   │ HTTPS probes (opt-in)
          ▼                                         ▼
   MiroTalk SFU · P2P · C2C · BRO · Call-me · LK · WEB  (self-hosted or public)
```

## Modules

| Module | Responsibility |
| --- | --- |
| `catalog.rs` | One data-driven descriptor per service type: label, color, probe path, capabilities, auth. Adding a project starts here. |
| `urls.rs` | All URL safety: base-URL normalization, external-link validation, per-project room rules, meeting link builders, link → room extraction. Unit-tested. |
| `model.rs` | Config schema (`settings`, `instances`, `quickLinks`, `recent`), first-run defaults, `sanitize()` for anything read from disk. |
| `store.rs` | Atomic JSON persistence (temp file + rename, `0600` on Unix, corrupt files kept aside). |
| `secrets.rs` | API keys in the OS credential store (Keychain / Credential Manager / Secret Service). |
| `net.rs` | Status probes and the Call-me presence API. No redirects, short timeouts, capped bodies. |
| `state.rs` | Shared state; `update()` validates, then saves, and only then commits a config change. |
| `window.rs`, `tray.rs` | Tray icon and menu, popup placement next to the tray, hide-on-blur, close-to-tray. |
| `actions.rs` | Behavior shared by the tray, global shortcut and UI: start meeting, instant meeting, status checks, notifications. |
| `commands.rs` | IPC surface. Treats the webview as untrusted and re-validates every input. |

## Key decisions

- **Tauri 2 + vanilla JS.** The frontend has no bundler and no npm runtime dependencies, so
  `src/` is shipped as is. The binary uses the OS webview, so there is no bundled
  Chromium. Release builds use `opt-level = "s"`, LTO and stripping.
- **The browser runs meetings.** Embedding meetings would need camera/microphone
  permissions per webview and per OS, and would duplicate the web clients. Opening the
  project's own direct-join URL is reliable and keeps every project independent.
- **JSON, not SQLite.** The data is small, the schema is simple, and a readable file helps
  self-hosters. If the messenger lands, its message history should use SQLite.
- **Secrets never reach the webview.** The UI can set or delete an API key but never read
  it. The config only records `hasApiKey`.
- **Strict URL policy.**
  - Only `http(s)` is allowed, plus an allowlist of app schemes for quick links.
  - Embedded credentials are rejected.
  - Meeting servers need HTTPS except on loopback, because browsers block
    `getUserMedia` on plain HTTP.
  - Room names follow each server's own validation.
- **Minimal Tauri capabilities.** The webview only gets `core:event:default` and
  `core:window:allow-start-dragging`. Plugins (opener, clipboard, notifications, global
  shortcut, autostart) are called from Rust after validation, never directly from JS. A
  strict CSP blocks inline scripts and remote content.
- **No background traffic by default.** Status checks run when the popup opens (throttled to
  once every 30 s), or never, or in the background only if the user opts in. There is no
  telemetry.
- **Self-hosting first.** The public demo servers are ordinary, editable first-run entries.
  Any number of instances of any type can be added, for example personal, company and public.

## Extending: adding a MiroTalk project

1. Add a `ServiceKind` variant and a `ServiceType` descriptor in `catalog.rs`.
2. If it hosts meetings, add its link format to `build_meeting` / `extract_room` and its
   room rule to `validate_room` in `urls.rs`, with tests.
3. Add a glyph in `src/js/icons.js` (`SERVICE_GLYPH`). The UI picks up everything else from
   the catalog.

## Future messenger

Today's code already prepares for the messenger:

- capability-driven UI (`presence` exists today);
- an event bus (`config-changed`, `status`, `navigate`);
- notification plumbing;
- link builders that a "call contact" action can reuse.

The missing piece is a backend; see [INTEGRATIONS.md](INTEGRATIONS.md#what-needs-backend-work-future-messenger).
