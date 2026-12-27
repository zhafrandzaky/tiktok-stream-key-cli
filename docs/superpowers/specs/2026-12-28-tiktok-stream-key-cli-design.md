# TikTok Stream Key CLI — Design Spec

- **Date:** 2026-12-28
- **Status:** Approved design, ready for implementation planning
- **Project:** `~/Projects/tiktok-stream-key-cli` (standalone Rust binary)
- **Reference implementation / research source:** `~/Projects/tiktok-stream-key-generator` (web app, endpoints verified 2026-12-28)

## 1. Overview

A full-screen terminal UI (TUI) CLI that obtains TikTok LIVE RTMP credentials — **server URL**, **stream key**, and **combined RTMP URL** — for use in OBS, Streamlabs, Prism, or any streaming application that accepts RTMP server + stream key input. It is generic: it must not be OBS-only.

The user already logs in to TikTok in a desktop browser. The CLI imports the TikTok session cookies from a chosen browser profile (Firefox, Chrome, or Chromium), lets the user fill in the broadcast form (title, topic, age restriction, orientation) then creates the LIVE room and presents/copies credentials. The active session can be switched between browser profiles/accounts at any time; switching replaces the in-memory cookie jar atomically.

## 2. Goals

1. Standalone Rust binary (no Node.js/Next.js dependency), cross-platform target: Linux, macOS, Windows.
2. Attractive, neat, full-screen TUI with clear navigation, complete states (loading/empty/error/confirm/toast), and responsive layout.
3. Session source picker for Firefox and Chrome/Chromium profiles, with account switching and automatic session replacement.
4. Broadcast setup form: title, topic picker (searchable `hashtag/list` data: studio topics, general topics, 1500 game tags), optional game tag, age restriction, orientation.
5. Create room, parse signed push URL, show RTMP server + stream key + combined URL, copy actions, encoder guidance (generic, with OBS example).
6. Status refresh and end-stream flow.
7. Honest status for settings TikTok did not verifiably apply (title/age/game-tag warnings); never claim "applied" without response evidence.
8. Bilingual UI: English (default) and Bahasa Indonesia, switchable at runtime.
9. Dark (default) and Light themes.
10. No cookies or stream keys written to logs or persisted to disk.

## 3. Non-goals

- Live chat/event monitoring and browser chat overlay.
- QR login or launching a browser inside the CLI.
- Auto-update or prebuilt release distribution.
- Setting resolution/bitrate via TikTok API (not supported by the API; guidance only).
- Trying `third_party` / `use_virtual_stream` or other TikTok Studio-only fields.
- Account-level TikTok settings modification (`anchor_settings/update`).

## 4. Key Decisions

| Area | Decision |
|---|---|
| UI stack | Rust + `ratatui 0.30` + `crossterm 0.29` |
| Architecture | Native standalone (Approach A): direct TikTok Webcast API calls |
| HTTP | `reqwest 0.13` with rustls, form-encoded POSTs, manual `Cookie` header from active session |
| Async model | Tokio worker tasks + channel events to main UI loop; UI never blocks |
| Cookie extraction | `cookie-scoop 0.3` (profile discovery + platform decryption for Firefox/Chrome/Chromium); fallback reader for Firefox SQLite and explicit profile path if crate gaps appear |
| Clipboard | `arboard` primary; OSC 52 escape sequence fallback; final fallback shows value to copy manually |
| Config | TOML in OS config dir via `directories`/`dirs`: language, theme, last source label |
| i18n | Embedded JSON locale tables (`en`, `id`) with typed keys and EN/ID key parity test |
| Testing | Unit + mock-HTTP integration + ratatui `TestBackend` golden snapshots + live smoke test |
| Defaults | Language `en`, theme `dark`, always show Session screen at launch |

## 5. TikTok API Contract

All requests are cookie-authenticated only; no request signing is required for these endpoints.

- **Base:** `https://webcast.tiktok.com/webcast/room`
- **Common query string:**
  `aid=8311&device_platform=web_pc&app_language=en-US&webcast_language=en-US&version_code=180800`
- **Headers:**
  - `content-type: application/x-www-form-urlencoded`
  - `origin: https://livecenter.tiktok.com`
  - `referer: https://livecenter.tiktok.com/`
  - `cookie: <active session cookies>` (tiktok.com domain cookies, including `sessionid`, `sessionid_ss`, `sid_tt`, etc.)
- **Timeouts:** 20 seconds connect/request; no silent automatic retries (manual retry action only).

### 5.1 Endpoints

#### `POST /create_info/` (body empty)
- Used to verify the session and read live status.
- Response: `status_code: 0` when valid.
- Fields used:
  - `data.live_status`: `1`/`2`/`3` = live, `4` = offline/ended, `-1` = suspended, `-2` = live_and_leave, `0` = offline/new.
  - `data.last_room_id_str`: room id (`"0"` when none).
  - `data.age_restricted_config`: informational.
- Distinct from invalid session: `status_code` `2000` ("User doesn't login") and `20003`.

#### `POST /hashtag/list/` (body empty)
- Returns full topic/tag catalog (~535 KB JSON) with `status_code: 0`.
- `data` keys:
  - `live_studio_hashtag[]` — 16 items; topics used by TikTok Studio dropdown.
  - `hashtag[]` — 17 general topics; id `0` is "none".
  - `live_voice_hashtag[]` — 15 voice-mode topics.
  - `third_party_hashtag[]` — third-party topics.
  - `game_tag_list[]` — 1500 games; fields include `id`, `full_name`, `short_name`, `hashtag_id[]`, `hashtag_list[]`, `game_category[]`.
  - `game_hashtag` — single object (e.g. Gaming id 5).
- Topic item shape: `{ id: number, title: string, image: {...} }`.
- Verified examples: id `5` Gaming, id `7` Music, id `43` News & Event, id `0` none.
- Cache result in memory for the active session; reload on session switch or manual retry.

#### `POST /create/` (form body)
Fields sent by the CLI:

| Field | Value | Notes |
|---|---|---|
| `title` | trimmed title, 1–100 characters | Sent, but observed response `data.title` is empty — mark unverified unless echoed |
| `hashtag_id` | topic id (string), omitted if none | Verified: response `data.hashtag.id/title` reflects selection |
| `game_tag_id` | game `id` (string), optional | Reflected in create response `data.game_tag`; persistence uncertain (see §5.3) |
| `age_restricted` | `4` when 18+ enabled, `0` when off | Reflected as `data.age_restricted.AgeInterval` on create; read-back unreliable |

- **Do NOT send** `third_party` or `use_virtual_stream` — these produced `status_code: 20800` in research.
- Response on success: `status_code: 0` with:
  - `data.id_str` — room id.
  - `data.stream_url.rtmp_push_url` — signed push URL, e.g. `rtmp://push-rtmp-l10-sg01.tiktokcdn.com/stage/stream-1561840...?amun=true&...&sign=...`
  - `data.stream_url.candidate_resolution[]` — account tiers, e.g. `["SD1","SD2","HD1","FULL_HD1"]`.
  - `data.stream_url.resolution_name` — map of quality keys to display labels (`AUTO`, `ORIGION`, `SD1` 360p, `SD2` 540p, `HD1` 720p, `FULL_HD1` 1080p, `pm_mt_video_720p60`, `pm_mt_video_1080p60`, `2K`).
  - `data.hashtag` — object `{ id, title, ... }`.
  - `data.game_tag[]` — array with selected tag (or empty/default).
  - `data.age_restricted` — `{ AgeInterval: 4|0, restricted: bool, source: number }`.
  - `data.title` — observed `""` even when sent.
- **Existing live room behavior:** if the account is already live, `room/create` returns the same active room (same `id_str`/push URL); new parameters are not applied. CLI must detect and surface this state rather than claiming a new room was created.

#### `POST /finish_abnormal/` (body `room_id=<room id>`)
- Ends the broadcast. Success `status_code: 0`; `create_info` then shows `live_status: 4`.
- Old `/webcast/room/stop/` is invalid (`10013 Url does not match`) and must not be used.

### 5.2 Push URL splitting (port from web app `lib/parsers/rtmp.ts`)

- Locate RTMP fields recursively: `stream_url`/`rtmp_url`, `push_url`/`rtmp_push_url`, `stream_key` keys.
- Prefer explicit `stream_key` if present; combined URL = `server + "/" + key`.
- For push URL without explicit key:
  1. If URL has query keys `stream_key`, `key`, or `streamKey`, strip that query parameter as key and remove it from server URL.
  2. Otherwise split at the last `/` before `?`: server = part before last slash (e.g. `rtmp://host/stage`), key = last path segment + full query string (`stream-1561840...?amun=true&...&sign=...`), preserving the signed query inside the key.
  3. Validate key segment length ≥ 6 and contains one of `-`, `_`, digit; otherwise parse error.
- Combined push URL = original `rtmp_push_url`.
- Credentials screen displays: Server URL (without key), Stream Key (masked until revealed), Combined URL.

### 5.3 Honest "Applied" reporting

The CLI sends all requested fields but determines display badges from the create response:

- **Topic (`hashtag_id`):** ✓ applied when `data.hashtag.id == sent hashtag_id`; otherwise ⚠ warning.
- **Title:** ✓ only if `data.title` is non-empty and equals sent title; otherwise ⚠ "sent, not confirmed by TikTok" (this is the expected case with current endpoint).
- **Age restriction:** ✓ when `data.age_restricted.AgeInterval` matches (`4` for 18+, `0` off); otherwise ⚠ warning. Research also observed `room/info` read-back showing `0` even after `AgeInterval: 4` — warn that it may not persist.
- **Game tag:** ✓ when selected id appears in response `data.game_tag[]`; otherwise ⚠ warning. Research observed `room/info` read-back `game_tag: []`; warn persistence is unconfirmed.
- No response value is hard-coded as applied. Raw API values are available in an expandable detail line.

### 5.4 Error mapping

| Condition | CLI handling |
|---|---|
| HTTP failure/timeout | Error modal with Retry / Back action; keep form input |
| `status_code` `2000` or `20003` | Session invalid/expired → prompt Switch Session (Session screen), mark source `! Expired` |
| `status_code` `10011` | Invalid request params → show API message |
| `status_code` `20800` | Unsupported studio-only fields (should not occur since CLI omits them) → log message in modal |
| HTTP 429 / rate-limited | Show API message + retry-after if present; disable repeated retries during wait |
| Malformed/empty JSON or missing push URL | Parse error modal; no partial credentials shown |
| `create_info` live status `-1` | Suspended notice on status panel |
| Already live | Setup screen banner "Already live"; `Create` / "View Current Room" calls `create` and shows credentials with "Existing live room" banner |

## 6. UX Specification

### 6.1 Visual direction

- Full-screen alternate screen, raw mode, cursor hidden except text inputs; restore terminal on normal exit, error, and panic hook.
- Clean airy dark theme ("glass-inspired" via layered panels, subtle borders, restrained accent), Light theme alternative.
- Rounded borders, consistent 1–2 cell padding, max two panel nesting levels, one accent color + semantic colors (success/warning/error).
- Avoid emoji in layout; use box-drawing characters and simple glyphs (`●`, `○`, `▸`, `✓`, `⚠`). Use `unicode-width` for truncation/alignment.
- Truecolor when available, 256-color fallback; respect `NO_COLOR` via monochrome fallback palette.

### 6.2 Screens and state machine

```
Boot -> Session -> (select + verify) -> Setup -> Creating -> Credentials
                       ^                                         |
                       +------ Switch Session <------------------+
Setup <--- End Stream confirmed / Cancel --- ConfirmEnd --- Credentials
Overlays: TopicPicker, Settings, Help, ErrorModal, ConfirmModal, Toast
```

#### Boot
- Initialize terminal, load config, start source detection in background; transition to Session screen showing `… Checking` statuses.

#### Session screen
- Header: app name, active language/theme, overall connection/state.
- List of detected browser profile sources, e.g.:
  - `Firefox — default-release`
  - `Chrome — Default`
  - `Chrome — Profile 1`
  - `Chromium — Default`
- Each row: status badge (`… Checking`, `● Verified`, `○ Not logged in`, `! Expired`, `! Error`) and, if resolvable, account handle; otherwise profile label.
- Keys: `↑/↓` select, `Enter` use session, `r` rescan sources, `s` Settings, `?` Help, `q` quit.
- Selecting a source: extract tiktok.com cookies for that profile only → replace active cookie jar in memory (previous cookies dropped) → verify with `create_info` → if valid, go to Setup; if invalid/no session, stay and show status with actionable error.
- No sources found: centered guidance explaining to log in to TikTok in Firefox/Chrome/Chromium and press `r`.

#### Setup screen
- Two-column layout ≥100 cols: form card left, info/help card right (account source summary, encoder/orientation note). Stacked below 100 cols.
- If already live: banner "Existing live room detected (room <id>)" with `Enter` = View Current Room (calls create and opens Credentials with existing-room banner) and `e` = End Current Stream.
- Fields (Tab/Shift+Tab or ↑/↓ to move; Enter activates):
  1. **Title** — single-line input, 1–100 chars, live counter `n/100`, validation message if empty on submit; supports bracketed paste, Backspace/Delete, Home/End, Left/Right.
  2. **Topic** — opens TopicPicker modal; shows selected `title (id)` or "None".
  3. **Game tag (optional)** — opens TopicPicker on Games tab; shows selected game name or "None"; clearable.
  4. **Age restriction** — Off / 18+ segmented control; note "sent as age_restricted=4; unverified".
  5. **Orientation** — Portrait / Landscape; changes encoder guidance only.
- Button `[ Create Broadcast ]`; `a`/button "Switch Session" goes back to Session while keeping form values in memory unless another source is selected.
- On submit: call `room/create` with selected fields; disable inputs while creating; show spinner; on success go to Credentials.

#### TopicPicker modal
- Overlay with search input, three tabs/sections:
  - **Studio** (`live_studio_hashtag`, 16)
  - **General** (`hashtag`, 17)
  - **Games** (`game_tag_list`, 1500)
- Search filters case-insensitively across title/full_name/short_name; shows match count; scroll via ↑/↓/PgUp/PgDn/Home/End; Enter selects; Esc cancels; typing jumps search.
- Selecting a Games item sets `game_tag_id` = game `id`; if it has `hashtag_id[0]` and Topic is empty, offer/set hashtag to that id (Gaming = 5) — do not overwrite an existing topic selection.
- Selecting Studio/General sets `hashtag_id`; includes "None" option (id 0 → omit `hashtag_id`).

#### Credentials screen
- Two-column ≥100 cols, stacked below:
  - Left card **RTMP Credentials**: Server URL, Stream Key (masked `•••` by default; `v` toggles reveal), Combined URL; Room ID. Actions with shortcuts: `c` copy key, `u` copy server, `f` copy full URL; toast confirms "Copied …".
  - Right card **Live Status & Settings**: status badge (`● LIVE`, `○ OFFLINE`, `! SUSPENDED`, existing-live banner if applicable), last refreshed time, Applied settings list with ✓/⚠ per field (Topic, Title, Age restriction, Game tag).
  - Encoder guidance card/section: selectable quality option from response (`resolution_name` keys ordered per `QUALITY_SPECS`, availability marked from `candidate_resolution`), dimensions based on orientation, fps/bitrate/keyframe text; labeled "Encoder guidance (OBS, Streamlabs, Prism, etc.)" with example OBS note. Selecting quality/orientation is display-only and never sent to TikTok.
- Keys: `c/u/f/v`, `r` refresh status (`create_info`), `e` End Stream (ConfirmEnd modal), `a` Switch Session, `s` Settings, `?` Help, `q` quit (safe; warns that stream keeps running server-side if live).
- Auto-refresh status every 15 seconds while live; preserve selection state and pause while modal open.
- End Stream: resolve room id (current room id or `create_info.last_room_id_str`); show confirmation modal with room id; on confirm call `finish_abnormal`; on success status becomes OFFLINE and toast "Stream ended"; on error keep state and show error modal with retry. Never show ended unless API confirmed `status_code: 0`.
- If status refresh reports live status not live (e.g. ended externally), update badge to OFFLINE and disable/allow re-create accordingly.

#### Settings modal
- Language: English / Bahasa Indonesia (applied immediately; strings re-render).
- Theme: Dark / Light.
- Persist config on change.

#### Help overlay
- Keybinding reference for current screen and global shortcuts.

#### Terminal-size behavior
- Minimum supported: 80 columns × 24 rows.
- ≥100 cols: two-column card layouts.
- 80–99 cols: single-column scrollable stacks.
- <80 cols or <24 rows: full-screen message "Terminal too small — resize to at least 80×24" (bilingual); restore view when resized.

### 6.3 Keybindings summary

| Context | Keys |
|---|---|
| Global | `Ctrl+C`/`q` quit (confirm if live), `?` help, `s` settings, `Esc` close overlay/back |
| Session | `↑/↓` move, `Enter` use source, `r` rescan |
| Forms | `Tab`/`Shift+Tab`/`↑/↓` move, `Enter` activate, text editing keys, bracketed paste |
| TopicPicker | type to search, `Tab` switch tab, `↑/↓`/`PgUp`/`PgDn`/`Home`/`End`, `Enter` select, `Esc` cancel |
| Credentials | `c/u/f` copy, `v` reveal key, `r` refresh, `e` end stream, `a` switch session |

## 7. Architecture

### 7.1 Module layout

```
src/
  main.rs              # entry, CLI flags (--help/--version), terminal setup/restore, panic hook
  app.rs               # App state machine, event loop, task dispatch
  events.rs            # AppEvent enum, async task results, channel types
  config.rs            # Config load/save (language, theme, last_source), config path
  clipboard.rs         # arboard + OSC52 fallback + toast result
  i18n/
    mod.rs             # locale loader, t(), key type, language switch
    en.json
    id.json
  session/
    mod.rs             # SessionSource, ActiveSession, jar replacement
    discover.rs        # profile discovery for Firefox/Chrome/Chromium cross-platform
    cookies.rs         # cookie-scoop wrapper + fallback reader, tiktok domain filter
    verify.rs          # verify session + identity best-effort via create_info
  tiktok/
    mod.rs
    client.rs          # reqwest client, headers, timeouts, cookie header
    endpoints.rs       # create_info, hashtag/list, create, finish_abnormal
    models.rs          # RoomInfo, TopicCatalog, Topic, GameTag, RoomResult, LiveStatus...
    parse.rs           # push URL split, response parsing, applied verification
  quality.rs           # QUALITY_SPECS, quality option building, encoder guidance
  ui/
    mod.rs             # frame dispatch, chrome/header/footer, toasts
    theme.rs           # dark/light palettes, color depth fallback
    layout.rs          # responsive helpers
    widgets/           # input, select, modal, tabs, list, spinner, badge, card
    screens/
      session.rs
      setup.rs
      credentials.rs
    overlays/
      topic_picker.rs
      settings.rs
      confirm.rs
      help.rs
      error.rs
```

Each UI screen is a pure render function over `&AppState` plus a key handler; API work happens through `AppEvent` tasks. Files stay focused (<800 lines).

### 7.2 Event loop and async tasks

- Main thread: ratatui draw loop + crossterm event polling (tick ~100 ms for spinners/status refresh timing).
- Tokio runtime in background (or `tokio::runtime::Runtime` owned by main).
- Tasks send `AppEvent` via `tokio::sync::mpsc::UnboundedSender`:
  - `SourcesDetected(Vec<SourceStatus>)`
  - `SessionVerified { source_id, account, live_status }`
  - `TopicsLoaded(Result<TopicCatalog, ApiError>)`
  - `RoomCreated(Result<RoomResult, ApiError>)`
  - `RoomStatus(Result<RoomInfo, ApiError>)`
  - `RoomEnded(Result<(), ApiError>)`
  - `ClipboardDone(Result<(), ClipboardError>)`
- Each async request carries a monotonic task id; UI ignores results whose task id is stale (e.g. user switched session while request in flight).
- No `std::thread::sleep` in UI loop; network errors map to `ApiError` variants with user-facing i18n messages.

### 7.3 Cookie sources

- Source identity: stable id `browser:profile-path-or-name` plus display label `Firefox — default-release`, `Chrome — Default`, `Chromium — Default`.
- Discovery (cross-platform paths; OS-appropriate config/data dirs):
  - Firefox: parse `profiles.ini` in OS Firefox config dir; list all profiles (`Name`, `Path`); also support installs/default dirs; version labels ignored.
  - Chrome: read `Local State` (`profile.info_cache`) for all profiles and `Network/Cookies` (fallback `Cookies`) paths.
  - Chromium: same layout as Chrome in Chromium user data dir.
- Extraction: use `cookie-scoop` profile-aware API (`firefox_profiles`, `chrome_profiles`, `ProfileSelection`, `get_cookies` with `https://www.tiktok.com`/`https://webcast.tiktok.com` origins); filter cookie domain to `tiktok.com`/`.tiktok.com`. `cookie-scoop` handles locked DB copies, Keychain/libsecret/KWallet/DPAPI decryption, and reports unreadable cookies via warnings. If a cookie-scoop capability gap is found during implementation (e.g. a Chromium variant path), wrap with a fallback: explicit cookies DB path via rusqlite + platform decryption as available; never silently merge profiles.
- Only session-relevant non-expired TikTok cookies are placed in the active `CookieJar` (in-memory map/header). Switching source clears the previous jar before verification; failed verification leaves no active cookies.
- No cookie values in error messages, logs, config, or snapshots (redact).
- Identity: not required. Display source label + verified badge; best-effort handle lookup if a cookie-only profile endpoint works, otherwise omit handle. Do not block session selection on identity lookup.

### 7.4 Config

- Location: `directories::ProjectDirs::from("", "", "tiktok-stream-key-cli")` (Linux `~/.config/tiktok-stream-key-cli/config.toml`, macOS Application Support, Windows AppData).
- TOML keys:
  - `language = "en" | "id"`
  - `theme = "dark" | "light"`
  - `last_source = "SourceId"` (highlighted on Session screen only; never auto-used without showing picker)
- Missing/corrupt config falls back to defaults; write errors show non-fatal toast.
- Config contains no secrets; on Unix create with `0600` permissions where practical.

### 7.5 Clipboard

- Primary: `arboard` `set_text` (works on Linux X11/Wayland, macOS, Windows).
- If `arboard` fails (e.g. headless terminal): emit OSC 52 sequence (`\x1b]52;c;<base64>\x1b\\`) to terminal when supported; if not, show modal with value selected/visible to copy manually.
- Copy actions: Stream Key, Server URL, Combined URL, Encoder guidance text.
- Never log copied secrets.

### 7.6 Dependencies (indicative versions)

| Crate | Purpose |
|---|---|
| `ratatui 0.30`, `crossterm 0.29` | TUI rendering and terminal I/O |
| `tokio 1` | Async runtime/tasks |
| `reqwest 0.13` (rustls, json, form) | HTTP requests |
| `serde`, `serde_json` | API models and JSON |
| `toml` | Config file |
| `cookie-scoop 0.3` | Browser profile detection and cookie extraction/decryption |
| `arboard 3` | OS clipboard |
| `directories`/`dirs` | OS config paths |
| `unicode-width` | TUI text alignment/truncation |
| `thiserror` | Typed errors |
| `base64` | OSC 52 encoding |
| Dev: `wiremock` | Mock HTTP integration tests |

Use rustls instead of native-tls to avoid OpenSSL build issues on all three OSes; enable only the reqwest features needed (json, form, rustls-tls).

## 8. Quality: Encoder Guidance Data

Port from web app `lib/stream-quality.ts`:

| Key | Label | Short side | FPS | Bitrate (kbps) |
|---|---|---|---|---|
| `AUTO` | Auto | 1080 | 60 | 6000 |
| `ORIGION` | Original | 1080 | 60 | 6000 |
| `SD1` | 360p | 360 | 30 | 1200 |
| `SD2` | 540p | 540 | 30 | 2500 |
| `HD1` | 720p | 720 | 30 | 4000 |
| `FULL_HD1` | 1080p | 1080 | 30 | 6000 |
| `pm_mt_video_720p60` | 720p60 | 720 | 60 | 4500 |
| `pm_mt_video_1080p60` | 1080p60 | 1080 | 60 | 8000 |
| `ttlive_videoQuality_option_2k` | 2K | 1440 | 30 | 10000 |

- Dimensions: `longSide = round(shortSide * 16 / 9)`; portrait = `shortSide × longSide`, landscape = `longSide × shortSide`.
- Options ordered by `QUALITY_SPECS`; unknown response keys appended with fallback spec (1080p/30/6000). Availability = key in `candidate_resolution` (or `AUTO`/`ORIGION` always allowed; if no candidates, all available). Default selected = `AUTO` if present else first.
- Guidance line: `width × height (orientation) · fps fps · bitrate kbps CBR · keyframe 1s`, labeled for any RTMP app.

## 9. Testing Strategy

1. **Unit tests**
   - Push URL parsing: signed query preserved in key, server path up to `/stage`, explicit `stream_key`/`key` query, invalid/missing key errors, combined URL building.
   - `room/create` response parsing: status codes, missing fields, malformed JSON, candidate resolutions, resolution name map, applied verification (topic/title/age/game tag cases), existing room behavior.
   - `hashtag/list` parsing: all four topic lists + 1500 games fixture subset, search filter, Games selection setting `hashtag_id` fallback.
   - `create_info` status mapping (1/2/3 live, 4 offline, -1 suspended, 0 offline; live room id).
   - Quality specs: option ordering/availability/dimensions/guidance text.
   - i18n: EN/ID key parity, no missing keys, interpolation.
   - Config load/save/defaults/corrupt file fallback; form validation (title length 1–100, trim, Unicode char count).
2. **Integration tests (mock HTTP via wiremock)**
   - Exact request method/path/query/headers/body for `create_info`, `hashtag/list`, `create`, `finish_abnormal` (assert no `third_party`/`use_virtual_stream`).
   - Error paths: 2000/20003 session expired, 10011, 20800, HTTP 500/timeout/429, invalid JSON.
   - Session switch replaces Cookie header (no cookie mixing).
3. **UI snapshot tests**
   - Render with `ratatui::backend::TestBackend` and snapshot buffers/strings at 120×40, 80×24, and 60×20 ("terminal too small").
   - Scenarios: Session list (mixed statuses), Setup form, TopicPicker with search + Games tab, Credentials (masked key, warnings), ConfirmEnd modal, Error modal, Settings, Help, Light and Dark palettes, EN and ID locales.
4. **Live smoke test (manual/optional, requires logged-in Firefox)**
   - Launch, select Firefox source, verify ready.
   - Fetch topics, choose a topic, create room; confirm server/key parse and copy; confirm applied status honesty (hashtag ✓, title warning).
   - Refresh status, end stream, verify `create_info.live_status == 4`.
   - Ensure no live room left behind and no secrets written to config/logs.
5. **Build gates**
   - `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
   - Linux full test/build executed locally. Cross-platform code uses `cfg` and platform-independent libraries; macOS/Windows runtime verification is not possible on this machine and is documented as such in README.

## 10. Acceptance Criteria

- [ ] `cargo run` launches a full-screen TUI and cleanly restores the terminal on exit/panic.
- [ ] Session screen lists Firefox and Chrome/Chromium profiles with statuses; selecting a source imports cookies, verifies via `create_info`, and switching sources replaces the active session without restart or cookie mixing.
- [ ] UI is bilingual EN/ID (switchable in Settings, persisted) and Dark/Light (persisted).
- [ ] Setup form validates title 1–100 chars, supports searchable topic picker (Studio/General/Games), optional game tag, age restriction, orientation.
- [ ] Creating a room sends `title`, `hashtag_id`, `game_tag_id?`, `age_restricted` and displays Server URL, Stream Key (masked with reveal), Combined URL, Room ID; copy actions work with toast.
- [ ] Applied badges reflect response evidence; unverified fields show warnings instead of false success.
- [ ] Status refresh and End Stream (with confirmation) work; ending only reported on confirmed API success.
- [ ] Layout stays usable at 80×24, stacks single-column below 100 columns, and shows resize message below minimum.
- [ ] No cookies/stream keys persisted or logged; config only stores language/theme/last source.
- [ ] Unit, mock-HTTP integration, and UI snapshot tests pass; fmt/clippy clean; live smoke test can create and end a test room with a logged-in Firefox session.

## 11. Research Appendix (2026-12-28, account @truegod4k, Firefox session)

- Verified cookie-only endpoints (no request signing) for `create_info`, `hashtag/list`, `create`, `finish_abnormal`, `anchor_settings/read`.
- `create_info` response has 110 keys; no `uniqueId`/nickname field; live statuses as in §5.1.
- `hashtag/list` returned `live_studio_hashtag` (16), `hashtag` (17), `live_voice_hashtag` (15), `third_party_hashtag`, `game_tag_list` (1500), `game_hashtag` (Gaming id 5).
- `create` with `hashtag_id=5` → response `hashtag.id=5`; `hashtag_id=43` → `News & Event`; `game_tag_id=106` → response `game_tag` Mobile Legends id 106; `age_restricted=4` → response `AgeInterval:4`.
- `title` was sent in every test but response `data.title` and `room/info` `title` were empty (`create_info.title` showed stale previous title); `room/info` read-back showed `age_restricted.AgeInterval=0` and `game_tag: []` despite create response values — hence honest warnings.
- Sending `third_party=1` + `use_virtual_stream=true` yielded `status_code: 20800`.
- If account already live, `create` returns same room; tests ended rooms with `finish_abnormal` until `live_status: 4`.
- Resolution is not an API parameter (7 parameter names tested; push resolution unchanged); quality is guidance from `resolution_name` and `candidate_resolution`.
- All test rooms created during research were ended; final state offline (`live_status: 4`).
