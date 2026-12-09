# Integration points

How MiroTalk Desktop talks to each MiroTalk project. Everything below was verified against
each project's source. **No MiroTalk project needs any change** for the features in this
release.

The desktop app never proxies media and never embeds meetings: it builds the project's own
direct-join URL and hands it to the default browser, where the MiroTalk web client runs
exactly as it does today.

## Summary

| Project | Repository | Direct-join link (opened locally) | Invite link (shared) | Status probe | Room rule |
| --- | --- | --- | --- | --- | --- |
| SFU | `mirotalksfu` | `/join?room=&name=&audio=&video=&screen=0&notify=0` | `/join/<room>` | `GET /stats` | free text, no path traversal |
| P2P | `mirotalk` | same as SFU | `/join/<room>` | `GET /stats` | free text, no path traversal |
| C2C | `mirotalkc2c` | `/join?room=&name=` (both mandatory) | `/?room=<room>` | `GET /` | free text |
| BRO | `mirotalkbro` | `/broadcast?id=&name=` (host) | `/home?id=<room>` ("Join this broadcast") | `GET /api/v1/config` | free text |
| Call-me | `call-me` | `/join?room=` (home page, room prefilled) | same | `GET /` | `^[a-zA-Z0-9_.@-]{3,36}$` |
| LK | `mirotalk-lk` | `/?room=&name=&mic=&cam=` | `/?room=<room>` | `GET /healthz` | `^[A-Za-z0-9_-]{1,64}$` |
| WEB | `mirotalkwebrtc` | open only | - | `GET /` | - |

Generated rooms are UUID v4, the same format the servers' own `/api/v1/meeting`
endpoints produce, and valid for every project above.

The status probe never follows redirects. Any answer below HTTP 500 counts as *online*,
because a redirect to an OIDC login page still proves the server is up.

## Source references

- **SFU**: `app/src/Server.js` `GET /join/` (direct join query: `room, roomPassword, name, audio, video, screen, hide, notify, chat, duration, token`), `GET /join/:roomId`, `GET /stats`; `app/src/Validator.js` `isValidRoomName`.
- **P2P**: `app/src/server.js` `GET /join/` (same query parameters), `GET /join/:roomId`, `GET /stats`.
- **C2C**: `backend/server.js` `GET /join/` (requires `room` and `name`); `backend/api.js` `getMeetingURL()` → `/?room=<uuid>`.
- **BRO**: `app/server.js` `GET /broadcast?id=&name=`, `GET /viewer?id=&name=`, `GET /home?id=`, `GET /api/v1/config`; `public/js/home.js` switches to "Join this broadcast" when `id` is present.
- **Call-me**: `app/server.js` `GET /join/` (`room` alone serves the home page; `user`/`call` require the host password when enabled), `GET /api/v1/connected` (API key), `isValidUsername`.
- **LK**: `shared/constants.ts` `ROOM_NAME_RE`; `public/js/features/lobby/launch.ts` reads `name`, `mic`, `cam`; `src/routes/health.ts` `GET /healthz`. Invite links may carry an end-to-end-encryption key in the URL fragment, so pasted links are opened **unchanged**.

## Optional authenticated APIs

Every project exposes REST APIs under `/api/v1` protected by the server's `API_KEY_SECRET`
(sent as the raw `authorization` header). The desktop app uses one of them:

- **Call-me `GET /api/v1/connected?user=<me>`** returns a ready-made call link for every user
  online on the server, including the room and the host password when the server requires one.
  This powers the "Who is online" list with one-click calls. The key is stored in the OS
  keychain, and the returned links are only opened when they point back to the same server.

The app does **not** use the following, on purpose:

- **`POST /api/v1/meeting` (SFU/P2P/C2C).** It returns a UUID room built from the request's
  `Host` header and always with `https://`, which breaks `http://localhost` development
  servers. Generating the UUID locally is equivalent and needs no key.
- **`/api/v1/token` / JWT direct join (SFU/P2P).** These need host usernames and passwords.
  Storing them is a larger security decision and is left for a later version (see the roadmap below).

## What needs backend work (future messenger)

The independent MiroTalk projects do **not** share users, contacts, presence or messages, and
this app does not pretend they do. A unified messenger needs a backend service that exists in
none of the projects today:

| Feature | What exists today | What is missing |
| --- | --- | --- |
| Accounts / identity | Per-project host users, OIDC per project; `mirotalkwebrtc` has a user DB (MongoDB) with login and rooms | A single identity the desktop can log in to (OIDC device flow or token API) |
| Contacts | Nothing cross-project | Contact list + invitations API (e.g. in `mirotalkwebrtc`: `GET/POST /api/v1/contacts`, `POST /api/v1/invitations`) |
| Presence | Call-me only, per server, by username | A presence channel (WebSocket) the desktop keeps open: `online / away / in a call` |
| Private messaging + history | In-meeting chat only (ephemeral) | Message store + delivery API, read receipts, retention policy |
| Incoming call notifications | Call-me Web Push to browsers | Ring signal over the presence channel; the desktop shows a native notification with Accept/Decline that opens the meeting link |
| One-click audio/video calls | Direct-join links (used today) | Server-generated room + invite to a contact (combine contacts API with the meeting link builders already in `urls.rs`) |
| Cross-service calls | n/a | The hub only exchanges *meeting links*, so any project can host the call. No media bridging is needed |

The proposed design is a small **MiroTalk Hub** API. It could live inside `mirotalkwebrtc`,
which already has users and rooms. It would expose identity, contacts, presence and messages
over HTTPS + WebSocket. The desktop's
`catalog` already models capabilities (`presence` exists today), so a `hub` service kind
with `contacts` / `messaging` capabilities slots in without restructuring.

## Not possible without server changes (today)

- **Real-time meeting status** (participants in a room) needs the per-project
  `/api/v1/meetings` or `/activeRooms` endpoints, which require API keys and are not exposed
  consistently across projects.
- **Protected-host direct joins** (`HOST_PROTECTED=true`) still work: the browser shows the
  project's login page. Skipping it would require storing host credentials (see above).
