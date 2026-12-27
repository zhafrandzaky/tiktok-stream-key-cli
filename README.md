# TikTok Live Studio CLI

A standalone full-screen terminal UI (TUI) written in Rust for obtaining TikTok LIVE RTMP credentials — **server URL**, **stream key**, and **combined RTMP URL** — to use in OBS, Streamlabs, Prism, or any streaming application that accepts RTMP server + stream key input.

It imports a logged-in TikTok session directly from an installed desktop browser profile (Firefox, Chrome, or Chromium), lets you configure the broadcast (title, topic, game tag, age restriction, orientation), creates the LIVE room through TikTok's Webcast API, and presents copyable credentials plus generic encoder guidance.

![CI](https://github.com/zhafrandzaky/tiktok-stream-key-cli/actions/workflows/ci.yml/badge.svg) ![Rust](https://img.shields.io/badge/Rust-2021-orange) ![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20%7C%20Windows-blue) ![License: MIT](https://img.shields.io/badge/license-MIT-green)

## Features

- **Full-screen TUI** with dark/light themes, English/Bahasa Indonesia localization, keyboard navigation, and responsive 80×24 layout.
- **Browser session picker** — detects Firefox, Chrome, and Chromium profiles and shows each profile's verification status. Switching sources replaces the active cookie jar immediately; cookies exist only in memory.
- **Broadcast setup** — title (1–100 chars), searchable topic picker (`live_studio_hashtag`, general topics, 1500 game tags), optional game tag, Off/18+ age restriction, portrait/landscape orientation.
- **RTMP credentials screen** — server URL, masked stream key with reveal toggle, combined URL, room ID, copy actions (system clipboard via `arboard`, OSC 52 fallback), live status refresh, end-stream confirmation.
- **Honest applied-settings reporting** — TikTok confirms selected topics in its response; title, age restriction, and game tag show ⚠ *Unverified* warnings when the response does not confirm them, instead of falsely claiming success.
- **Generic encoder guidance** — derives available quality options and dimensions/bitrate/fps recommendations from the account's response; works with any RTMP app (OBS, Streamlabs, Prism, etc.).

## Requirements

- Rust toolchain (1.85+; developed with cargo 1.99, edition 2021)
- A desktop browser profile already logged in to TikTok (Firefox, Chrome, or Chromium)
- A terminal of at least **80×24**; truecolor recommended for the best look (falls back to 256-color or monochrome via `NO_COLOR`)

## Build and Run

```bash
cargo build --release
./target/release/tiktok-stream-key-cli
```

Or during development:

```bash
cargo run
cargo run -- --help
cargo run -- --version
```

CLI flags:

| Flag | Description |
|---|---|
| `-h`, `--help` | Print usage and keybindings |
| `-V`, `--version` | Print version |
| unknown flags | Print error to stderr and exit with code 2 |

## Using the CLI

1. **Session screen** — pick the browser profile that is logged in to TikTok. The profile is verified via `room/create_info`; expired/not-logged-in profiles are labeled and can be retried after logging in to the browser and pressing `r` to rescan. Switching to another source replaces the active session without mixing cookies.
2. **Broadcast Setup** — enter a title, optionally choose a topic (searchable modal with Studio / General / Games tabs), optional game tag, age restriction, and orientation. Press Enter on **Create Broadcast**.
3. **RTMP Credentials** — copy the server URL and stream key (or combined URL) into your streaming application. The status card shows LIVE/OFFLINE, applied settings, and encoder guidance. Press `e` to end the stream (with confirmation).

### Keybindings

| Screen | Keys |
|---|---|
| Global | `?` help · `s` settings · `q` quit (confirm if live) · `Ctrl+C` quit |
| Session | `↑`/`↓` select · `Enter` use session · `r` rescan profiles |
| Broadcast Setup | `Tab`/`Shift+Tab`/`↑`/`↓` move · `Enter` activate · type to edit title (bracketed paste supported) · `Del` clear game tag · `PgUp`/`PgDn` scroll (narrow layouts) · `r` reload topics · `e` end existing live stream · `a` switch session |
| Topic Picker | type to search · `Tab`/`Shift+Tab` switch tab · `↑`/`↓`/`PgUp`/`PgDn`/`Home`/`End` move · `Enter` select · `Backspace` on empty query clears game tag · `Esc` cancel |
| RTMP Credentials | `c` copy key · `u` copy server · `f` copy combined URL · `g` copy encoder guidance · `v` reveal/mask key · `[`/`]` change quality · `PgUp`/`PgDn` scroll (narrow layouts) · `r` refresh status · `e` end stream · `a` switch session |
| Settings | `l` toggle language · `t` toggle theme · `Esc` close |
| Confirm dialogs | `Enter`/`y` confirm · `Esc` cancel |
| Error/Help dialogs | `Enter`/`Esc` close (`?` also closes Help) |

### Session sources

- **Firefox**: profiles are discovered from `profiles.ini` (Linux checks `~/.mozilla/firefox` and `~/.config/mozilla/firefox`; macOS `~/Library/Application Support/Firefox`; Windows `%APPDATA%\Mozilla\Firefox`).
- **Chrome/Chromium**: profiles are discovered from `Local State` / profile directories (Linux `~/.config/google-chrome`, `~/.config/chromium`; macOS `~/Library/Application Support/Google/Chrome`, `.../Chromium`; Windows `%LOCALAPPDATA%\Google\Chrome\User Data`, `%LOCALAPPDATA%\Chromium\User Data`).
- Cookies are extracted with [`cookie-scoop`](https://crates.io/crates/cookie-scoop), which copies locked browser databases and handles platform decryption (macOS Keychain, Linux keyring/KWallet, Windows DPAPI).
- Only `tiktok.com` domain cookies are kept. **No cookies or stream keys are written to disk or logs.** Config stores only language, theme, and the last selected source id.

## Configuration

Config is stored as TOML in the OS config directory:

- Linux: `~/.config/tiktok-stream-key-cli/config.toml`
- macOS: `~/Library/Application Support/tiktok-stream-key-cli/config.toml`
- Windows: `%APPDATA%\tiktok-stream-key-cli\config.toml`

Keys: `language` (`en`/`id`), `theme` (`dark`/`light`), `last_source` (highlighted on the Session screen; never auto-selected). Corrupt or missing config falls back to defaults (`en`, `dark`, no last source).

## Privacy & Security

- Cookies are loaded into memory for the active source only and dropped when switching or exiting.
- Stream keys are masked by default; revealing is an explicit action. Copied values are not logged.
- Config contains no secrets. On Unix it is written with `0600` permissions.
- Session diagnostics never include cookie values (debug formatting is redacted).

## TikTok API Caveats

- Endpoints used (cookie-authenticated, no request signing):
  - `POST https://webcast.tiktok.com/webcast/room/create_info/` (verify session / live status)
  - `POST .../hashtag/list/` (topics + game tags catalog)
  - `POST .../create/` (form fields: `title`, optional `hashtag_id`, optional `game_tag_id`, `age_restricted` `4`/`0`)
  - `POST .../finish_abnormal/` (`room_id`) to end the stream
- Studio-only fields `third_party` and `use_virtual_stream` are never sent (they trigger API error `20800`).
- **Topic** selection is confirmed in the create response. **Title**, **age restriction**, and **game tag** are sent but observed TikTok responses do not confirm persistence (title often comes back empty, read-back may reset age/game tag); the CLI marks these ⚠ *Unverified* rather than claiming they applied.
- Resolution/bitrate are not API parameters; the CLI only shows encoder guidance based on the account's `candidate_resolution` / `resolution_name` response.
- If the account is already live, TikTok returns the existing room; the CLI shows an "Existing live room detected" banner and the credentials screen labels it accordingly.
- Requests time out after 20 seconds with no silent retries; rate limiting (HTTP 429) shows TikTok's message and retry hint.

## Development & Testing

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

GitHub Actions CI (`.github/workflows/ci.yml`) runs the same three commands on `ubuntu-latest` for every push and pull request to `main`. CI uses mocks and snapshots only — live TikTok room smoke tests are manual and are not run in CI.

The `main` branch is protected by the active ruleset **`main-protection`**:
- Changes land through a pull request (0 required approvals for solo maintenance).
- The `test` status check from CI must pass before merging.
- Force pushes and branch deletion are blocked.
- Repository administrators have an emergency bypass.

Test coverage includes:

- RTMP push URL parsing, room response/topic catalog parsing, applied-settings honesty rules, quality guidance, config/text input, i18n key parity, session discovery/cookie redaction/status mapping, app state machine transitions, clipboard OSC 52 fallback.
- Mock HTTP integration tests with `wiremock` for exact request headers/forms and error mapping (session expired, 429, timeout, invalid JSON).
- UI golden snapshot tests with ratatui `TestBackend` at 120×40, 80×24, and 60×20 covering session, setup, topic picker, credentials (masked/revealed/warnings/light), confirm, settings, help, and error modals. Regenerate after intentional UI changes with `UPDATE_SNAPSHOTS=1 cargo test --test ui_snapshots`.
- CLI flag tests (`--help`, `--version`, unknown flag).

### Cross-platform note

The code uses cross-platform crates (`cookie-scoop`, `arboard`, `directories`, `ratatui`, `reqwest` with rustls) and `cfg(target_os)` path selection. Automated tests and the live smoke test were executed on Linux; macOS and Windows paths/decryption rely on `cookie-scoop` and `arboard` implementations and were not executed in this environment.

### Manual live smoke test

Requires a TikTok-logged-in browser profile. **A real create-room call will start a room on the account; end it immediately afterward.**

1. `cargo run`
2. On **Session**, select the logged-in Firefox/Chrome/Chromium profile and confirm it becomes Verified.
3. On **Broadcast Setup**, select a topic (e.g. Gaming), enter a title, submit **Create Broadcast**.
4. On **RTMP Credentials**, confirm server/stream key display, test copy actions, reveal toggle, and status refresh.
5. Press `e` → confirm **End Stream**; verify status becomes OFFLINE and `create_info` returns `live_status: 4` if checked externally.
6. Inspect the config directory: only `config.toml` with language/theme/last_source should exist — no cookies or keys.

## Troubleshooting

- **"No browser sessions found"** — log in to TikTok in Firefox/Chrome/Chromium first, then press `r` to rescan. On Linux, Firefox profiles may live in `~/.mozilla/firefox` or `~/.config/mozilla/firefox`.
- **Profile shows "Not logged in" / "Expired"** — log in again in that browser profile (or switch to another profile via Session screen).
- **Cookie extraction error** — close the browser or ensure the OS keyring is unlocked/allowed (Linux keyring, macOS Keychain prompt, Windows DPAPI may require permissions).
- **"Terminal too small"** — resize the terminal to at least 80 columns × 24 rows.
- **Clipboard copy fails** — the CLI tries OSC 52 terminal clipboard; if unsupported, values remain visible on the credentials screen for manual selection/copy.
- **Settings not saved** — check write permissions for the config directory; a non-fatal warning toast is shown.

## Disclaimer

This is an unofficial, community-made tool. It is **not affiliated with, endorsed by, or sponsored by TikTok or ByteDance**. It uses TikTok web endpoints that are not a public, stable API and may change or stop working at any time. Using automation against TikTok may violate its Terms of Service and could lead to account restrictions — use at your own risk. You are responsible for the content you stream and for complying with applicable laws and platform rules.

Never share your TikTok cookies, session data, storage-state files, stream keys, or full `config.toml` in issues, discussions, or screenshots.

## Contributing, Security & Conduct

- Contributions are welcome — open a branch + pull request against `main` and wait for CI green; see [CONTRIBUTING.md](CONTRIBUTING.md).
- Report security issues privately via [SECURITY.md](SECURITY.md); do not open public issues for leaked credentials or vulnerabilities.
- Community expectations are described in [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
- Notable changes are recorded in [CHANGELOG.md](CHANGELOG.md).

## License

Licensed under the [MIT License](LICENSE). Copyright © 2026 zhafrandzaky.
