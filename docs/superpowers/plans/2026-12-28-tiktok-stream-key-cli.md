# TikTok Stream Key CLI Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a standalone cross-platform Rust full-screen TUI CLI that imports a TikTok session from Firefox/Chrome/Chromium, creates a LIVE room with title/topic/age settings, and presents copyable RTMP server/stream key credentials for any streaming app.

**Architecture:** Native TUI (ratatui + crossterm) on an event loop; tokio workers call cookie-only TikTok Webcast endpoints via reqwest and reply through an mpsc channel. Pure parsing/state modules are independently testable; browser cookies are extracted only into memory via cookie-scoop and never persisted.

**Tech Stack:** Rust 2021, ratatui 0.30 (re-exports crossterm 0.29), tokio 1, reqwest 0.13 (rustls), serde/serde_json, toml, cookie-scoop 0.3, arboard 3, directories 6, unicode-width 0.2, thiserror 2, base64 0.22; dev: wiremock 0.6, tempfile 3.

**Spec:** `docs/superpowers/specs/2026-12-28-tiktok-stream-key-cli-design.md`

## Global Constraints

- Package and binary name: `tiktok-stream-key-cli`; library crate name `tiktok_stream_key_cli`.
- Targets: Linux, macOS, Windows. Use `cfg(target_os)` for OS-specific browser paths; no unguarded Linux-only APIs.
- API base/query/headers/timeout: `https://webcast.tiktok.com/webcast/room`, query `aid=8311&device_platform=web_pc&app_language=en-US&webcast_language=en-US&version_code=180800`, form content-type, `Origin: https://livecenter.tiktok.com`, `Referer: https://livecenter.tiktok.com/`, 20 s timeout, no silent automatic retries.
- `room/create` form fields are ONLY `title` (required, trimmed 1–100 Unicode chars), optional `hashtag_id`, optional `game_tag_id`, `age_restricted` (`4` for 18+, `0` off). Never send `third_party` or `use_virtual_stream`.
- Cookies and stream keys are never written to disk, logs, errors, or snapshots. Config stores only `language`, `theme`, `last_source`.
- Defaults: language `en` (also `id`), theme `dark` (also `light`); always start at Session screen.
- Minimum terminal 80×24; two-column layout at width ≥100, single-column at 80–99, resize message below minimum.
- Every task ends with `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and a conventional commit.
- UI copy comes only from `src/i18n/{en,id}.json` with key parity enforced.

## Review Focus

- **Source switching / stale responses:** Selecting source B while verification/creation from A is in flight, or failure after switching, must never leave A's cookies active or apply a stale result. Pinned by Task 9 tests `selecting_source_clears_previous_active_session`, `failed_verification_leaves_no_active_session_and_marks_expired`, `stale_verify_result_is_ignored`.
- **Title edge inputs:** emoji/CJK titles, newlines pasted from clipboard, >100 chars, and whitespace-only titles must stay single-line, count Unicode chars (not bytes), trim before validation/sending, and never panic. Pinned by Task 1 `TextInput` tests and Task 9 `title_validation_counts_unicode_chars_and_trims`.
- **Unusual signed push URLs:** percent-encoded query values, multiple query params, explicit `stream_key`/`key` params, trailing slashes, and short/invalid path segments must preserve the signed query inside the stream key or return a parse error. Pinned by Task 2 tests.
- **Small/narrow terminal mid-run:** Rendering any screen/overlay at 60×20 or smaller, or at 80×24, must never panic; below 80×24 shows the resize message and restores when enlarged. Pinned by Task 10–12 snapshot tests and an `app_renders_without_panic_at_tiny_sizes` test.
- **Malformed or surprising API payloads:** HTML error pages, non-JSON, missing `stream_url`, non-zero `status_code`, and HTTP 429/timeout must surface typed errors without partial credentials or secret leakage. Pinned by Task 2/3/4 tests and Task 7 redacted-Debug test.

---

### Task 1: Project Scaffold, Config, and Text Input

**Files:**
- Create: `Cargo.toml`, `.gitignore`, `src/main.rs`, `src/lib.rs`, `src/config.rs`, `src/text_input.rs`

**Interfaces:**
- Produces: `config::{Language, Theme, Config, ConfigError}`; `Language::{En, Id}` with `as_str()`/`from_str`; `Theme::{Dark, Light}`; `Config::{load, save, load_from, save_to}`; `Config { language, theme, last_source }`.
- Produces: `text_input::TextInput { value: String, cursor: usize }` with `new`, `value()`, `set_value`, `insert_char(char)`, `insert_str(&str)`, `backspace`, `delete`, `left`, `right`, `home`, `end`, `char_count()` (cursor is a char index, clamped).

- [ ] **Step 1: Scaffold crate and write failing tests**

Create `Cargo.toml` with the dependencies from Tech Stack (`ratatui = "0.30"`; use `ratatui::crossterm`, do not add crossterm separately; `reqwest = { version = "0.13", default-features = false, features = ["rustls", "http2", "form", "json"] }`; dev-deps `wiremock = "0.6"`, `tempfile = "3"`). Add `.gitignore` (`/target`). Add unit test modules in `src/config.rs` and `src/text_input.rs`:

```rust
// config.rs tests
#[test] fn defaults_are_english_dark_and_no_source() { /* assert language En, theme Dark, last_source None */ }
#[test] fn config_roundtrips_via_toml_file() { /* save_to(temp), load_from(temp) == original */ }
#[test] fn corrupt_config_file_falls_back_to_defaults() { /* write "not = [toml", load_from -> defaults */ }

// text_input.rs tests
#[test] fn insert_and_cursor_movement_use_char_indices() {
  let mut t = TextInput::new();
  t.insert_str("a😀b"); // cursor 3
  t.left(); t.left(); // cursor 1 (after 'a')
  t.insert_char('x');
  assert_eq!(t.value(), "ax😀b");
  assert_eq!(t.char_count(), 4);
  t.home(); assert_eq!(t.backspace(), false);
  t.end(); assert_eq!(t.delete(), false);
}
#[test] fn insert_str_replaces_newlines_with_spaces() {
  let mut t = TextInput::new();
  t.insert_str("a\nb\r\nc");
  assert_eq!(t.value(), "a b c");
  assert_eq!(t.cursor, 5);
}
#[test] fn backspace_delete_at_boundaries_do_not_panic() {
  let mut t = TextInput::new();
  assert!(!t.backspace()); assert!(!t.delete());
  t.insert_str("é"); assert!(t.backspace()); assert_eq!(t.value(), "");
}
```

`Config::save_to` writes TOML and creates parent dirs; `Config::load()` uses `directories::ProjectDirs::from("", "", "tiktok-stream-key-cli")` config dir + `config.toml`; `Config::load_from` returns defaults on missing/corrupt file. `Language`/`Theme` serialize lowercase (`en`/`id`, `dark`/`light`).

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test config text_input` — Expected: compile/test failure because types are not implemented.

- [ ] **Step 3: Implement config and text input modules**

Add `src/lib.rs` exporting `pub mod config; pub mod text_input;`; `src/main.rs` minimal `fn main() {}`. Implement `TextInput` with char-index cursor (`self.value.chars()` operations or `char_indices` mapping) and `insert_str` normalizing `\r\n` and lone `\r`/`\n` each to one space (`backspace`/`delete` return `bool` whether changed). On Unix set config file permissions to `0600` where practical.

- [ ] **Step 4: Run tests and commit**

Run: `cargo fmt && cargo test config text_input` — Expected: all pass. Commit: `feat: scaffold cli with config and text input`.

---

### Task 2: RTMP Push URL Extraction

**Files:**
- Create: `src/tiktok/mod.rs`, `src/tiktok/parse.rs`

**Interfaces:**
- Produces: `tiktok::parse::{ParseError, RtmpCredentials, extract_rtmp, parse_push_url}`.
- `RtmpCredentials { server_url: String, stream_key: String, combined_url: String }`.
- `ParseError` variants: `InvalidJson`, `UnexpectedStatus { code: i64, message: String }`, `MissingField(&'static str)`, `InvalidPushUrl(String)`.
- `parse_push_url(push_url: &str) -> Result<RtmpCredentials, ParseError>`: if query has `stream_key`, `key`, or `streamKey`, percent-decode its value as key and remove that param from server URL; otherwise split path before query: server = part before last `/`, key = last path segment + full query string (preserve signed query; validate segment len ≥6 and contains `-`, `_`, or digit). `combined_url` = original input push URL.
- `extract_rtmp(body: &str) -> Result<RtmpCredentials, ParseError>`: parse JSON; recursively find RTMP fields (`stream_url`/`rtmp_url`, `push_url`/`rtmp_push_url`, `stream_key`). Prefer explicit `stream_url` + `stream_key` (combined = server + `/` + key, avoiding double slash); otherwise find push URL string and pass to `parse_push_url`; if nested keys exist (`rtmp_push_url` is under `data.stream_url` in current API, search all objects/arrays).

- [ ] **Step 1: Write failing tests in `src/tiktok/parse.rs`**

```rust
#[test] fn parses_signed_push_url_preserving_query_in_key() {
  let c = parse_push_url("rtmp://push-rtmp-l10-sg01.tiktokcdn.com/stage/stream-1561840?amun=true&sign=abc").unwrap();
  assert_eq!(c.server_url, "rtmp://push-rtmp-l10-sg01.tiktokcdn.com/stage");
  assert_eq!(c.stream_key, "stream-1561840?amun=true&sign=abc");
  assert_eq!(c.combined_url, "rtmp://push-rtmp-l10-sg01.tiktokcdn.com/stage/stream-1561840?amun=true&sign=abc");
}
#[test] fn strips_explicit_stream_key_query_param_and_decodes_it() {
  let c = parse_push_url("rtmp://host/live?stream_key=abc%2Fdef&x=1").unwrap();
  assert_eq!(c.server_url, "rtmp://host/live?x=1"); assert_eq!(c.stream_key, "abc/def");
}
#[test] fn rejects_push_url_without_valid_key() {
  assert!(parse_push_url("rtmp://host/live/abc").is_err()); // segment length < 6 / no [-_\d]
  assert!(parse_push_url("rtmp://host/live/").is_err());
}
#[test] fn extracts_nested_rtmp_fields_from_json() {
  let body = r#"{"data":{"stream_url":{"stream_url":"rtmp://host/live","stream_key":"abc_def123"}}}"#;
  let c = extract_rtmp(body).unwrap();
  assert_eq!(c.server_url, "rtmp://host/live");
  assert_eq!(c.stream_key, "abc_def123");
  assert_eq!(c.combined_url, "rtmp://host/live/abc_def123");
}
#[test] fn invalid_json_is_a_parse_error() { assert!(matches!(extract_rtmp("<html>"), Err(ParseError::InvalidJson))); }
```

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test tiktok::parse` — Expected: compile failure (module/types missing).

- [ ] **Step 3: Implement parser**

Add `pub mod tiktok;` in `src/lib.rs`, `pub mod parse;` in `src/tiktok/mod.rs`. Use `serde_json::Value` traversal with a depth cap (10) and string trim. Handle query removal without leaving `?&` or trailing `?`/`&` (mirror the reference web app algorithm). Preserve original URL as `combined_url` when key came from query stripping; when building from `stream_url` + `stream_key`, join with exactly one `/`.

- [ ] **Step 4: Run tests and commit**

Run: `cargo fmt && cargo test tiktok::parse` — Expected: pass. Commit: `feat: parse tiktok rtmp push urls`.

---

### Task 3: TikTok Catalogs, Models, and Applied Verification

**Files:**
- Create: `src/tiktok/models.rs`
- Modify: `src/tiktok/mod.rs`, `src/tiktok/parse.rs`

**Interfaces:**
- `Topic { id: i64, title: String }`, `GameTag { id: i64, full_name: String, short_name: String, hashtag_ids: Vec<i64> }`, `TopicCatalog { studio, general, voice, third_party: Vec<Topic>, games: Vec<GameTag> }` (all derive `Debug, Clone, Default, PartialEq, Eq` except GameTag also same).
- `TopicTab { Studio, General, Games }`; `TopicSearchItem { Topic(Topic), Game(GameTag) }`.
- `parse_topic_catalog(body: &str) -> Result<TopicCatalog, ParseError>` reading `data.live_studio_hashtag`, `data.hashtag`, `data.live_voice_hashtag`, `data.third_party_hashtag`, `data.game_tag_list` (`hashtag_id` array → `hashtag_ids`, missing arrays default empty; `status_code != 0` → `UnexpectedStatus`).
- `TopicCatalog::search(&self, tab: TopicTab, query: &str) -> Vec<TopicSearchItem>` (case-insensitive contains; games match `full_name` or `short_name`; empty query returns all in tab); `TopicCatalog::topic_by_id(&self, id: i64) -> Option<Topic>`.
- `LiveStatus { Live, Offline, Suspended, LiveAndLeave, Unknown(i32) }` with `from_code(i32)` (`1|2|3` Live, `4|0` Offline, `-1` Suspended, `-2` LiveAndLeave), `is_live()`; `RoomInfo { live_status: LiveStatus, last_room_id: Option<String> }`; `parse_create_info(body)`: `status_code != 0` error, `data.live_status` required, `last_room_id_str` empty/`"0"` → None.
- `CreateRoomRequest { title: String, hashtag_id: Option<i64>, game_tag_id: Option<i64>, age_restricted_18: bool }`; `create_room_form(&CreateRoomRequest) -> Vec<(&'static str, String)>` ordered `title`, optional `hashtag_id` (skip None/0), optional `game_tag_id` (skip None/0), `age_restricted` `"4"`/`"0"`.
- `FieldStatus { Applied, Unverified(String), NotRequested }`; `AppliedSettings { title, topic, age_restricted, game_tag: FieldStatus }`; `RoomResult { room_id, credentials: RtmpCredentials, candidate_resolutions: Vec<String>, resolution_names: Vec<(String, String)>, hashtag: Option<Topic>, applied: AppliedSettings }`.
- `parse_room_create_response(body: &str, req: &CreateRoomRequest) -> Result<RoomResult, ParseError>`: non-zero status → `UnexpectedStatus`; require `data.id_str`; extract RTMP via `extract_rtmp(body)`; parse `data.stream_url.candidate_resolution` strings and `resolution_name` string map; `data.hashtag` → `Topic`.
  Applied rules: requested `hashtag_id` matches response `hashtag.id` → Applied else Unverified; `title` Applied only if `data.title` is non-empty and equals `req.title`, else Unverified("Title was sent but not confirmed by TikTok"); age Applied if `data.age_restricted.AgeInterval == (4 if 18+ else 0)` else Unverified; `game_tag` NotRequested when None else Applied if any `data.game_tag[].id == game_tag_id` else Unverified. Unrequested topic → NotRequested.

- [ ] **Step 1: Write failing tests**

Use JSON fixtures matching the spec examples:
```rust
#[test] fn parses_catalog_and_searches_case_insensitively() {
  let body = r#"{"status_code":0,"data":{"live_studio_hashtag":[{"id":5,"title":"Gaming"},{"id":7,"title":"Music"}],"hashtag":[{"id":0,"title":"none"}],"game_tag_list":[{"id":106,"full_name":"Mobile Legends: Bang Bang","short_name":"MLBB","hashtag_id":[5]}]}}"#;
  let c = parse_topic_catalog(body).unwrap();
  assert_eq!(c.studio.len(), 2); assert_eq!(c.games[0].hashtag_ids, vec![5]);
  assert_eq!(c.search(TopicTab::Studio, "gam").len(), 1);
  assert!(matches!(c.search(TopicTab::Games, "mb").as_slice(), [TopicSearchItem::Game(_)]));
  assert_eq!(c.topic_by_id(5).unwrap().title, "Gaming");
}
#[test] fn create_info_maps_statuses() { /* 1/2/3 live, 4/0 offline, -1 suspended, -2 live_and_leave; "0" room id None */ }
#[test] fn create_form_omits_none_and_forbids_studio_only_fields() {
  let form = create_room_form(&CreateRoomRequest { title: "Hi".into(), hashtag_id: Some(43), game_tag_id: None, age_restricted_18: true });
  assert_eq!(form, vec![("title", "Hi".to_string()), ("hashtag_id", "43".into()), ("age_restricted", "4".into())]);
  assert!(!form.iter().any(|(k, _)| *k == "third_party" || *k == "use_virtual_stream"));
}
#[test] fn room_create_marks_topic_applied_but_title_unverified() {
  // response title "", hashtag {id:43,title:"News & Event"}, age {AgeInterval:4}, game_tag [{id:106}]
  // request title "RISET FINAL 1080", hashtag_id Some(43), game_tag_id None, age_restricted_18 true
  // assert topic Applied, title Unverified, age Applied, game_tag NotRequested
}
#[test] fn room_create_warns_when_age_or_game_mismatch() { /* response AgeInterval 0 / game_tag [] -> Unverified */ }
#[test] fn non_zero_room_create_status_is_reported() { /* status_code 20800 -> UnexpectedStatus { code: 20800 } */ }
```

- [ ] **Step 2: Run tests to verify failure** — `cargo test tiktok` — Expected: compile failure.

- [ ] **Step 3: Implement models and parsers** — derive serde raw structs with `#[serde(default)]` for optional arrays; re-export from `src/tiktok/mod.rs`.

- [ ] **Step 4: Run tests and commit** — `cargo fmt && cargo test tiktok` — Expected: pass. Commit: `feat: add tiktok models and response parsing`.

---

### Task 4: HTTP Client and Mock Server Tests

**Files:**
- Create: `src/tiktok/client.rs`, `tests/api_client.rs`
- Modify: `src/tiktok/mod.rs`

**Interfaces:**
- `const ROOM_API_BASE: &str = "https://webcast.tiktok.com/webcast/room";` `const ROOM_API_QUERY: &str = "aid=8311&device_platform=web_pc&app_language=en-US&webcast_language=en-US&version_code=180800";`
- `ApiError` (thiserror, derives `Debug, PartialEq`): `SessionExpired { code: i64 }`, `Api { code: i64, message: String }`, `RateLimited { retry_after: Option<u64>, message: String }`, `Http { status: u16 }`, `Timeout`, `Network(String)`, `InvalidResponse(String)`.
- `map_status_code(code: i64, message: String) -> ApiError`: `2000|20003` → SessionExpired, else Api.
- `TikTokClient { http: reqwest::Client, base: String }` with `new()`, `with_base(base: impl Into<String>)` (20 s timeout), `with_base_and_timeout(base: impl Into<String>, timeout: Duration)`, and async methods:
  - `create_info(&self, cookie_header: &str) -> Result<RoomInfo, ApiError>`
  - `hashtag_list(&self, cookie_header: &str) -> Result<TopicCatalog, ApiError>`
  - `create_room(&self, cookie_header: &str, request: &CreateRoomRequest) -> Result<RoomResult, ApiError>`
  - `finish_abnormal(&self, cookie_header: &str, room_id: &str) -> Result<(), ApiError>`
- All POST to `{base}/{endpoint}/?{ROOM_API_QUERY}` with headers `origin: https://livecenter.tiktok.com`, `referer: https://livecenter.tiktok.com/`, `cookie: {cookie_header}`; form content-type via reqwest `.form(...)`. Extract API message from `status_msg`, `message`, or `data.message`. Map reqwest timeout (`is_timeout()`) → `Timeout`, other transport errors → `Network`, HTTP 429 → `RateLimited` reading `Retry-After` as u64, other non-success HTTP → `Http { status }`, parse errors → `InvalidResponse` except `ParseError::UnexpectedStatus` → `map_status_code`.

- [ ] **Step 1: Write failing integration tests in `tests/api_client.rs`**

Use `wiremock::MockServer`; base = `format!("{}/webcast/room", server.uri())`. Write tests:
```rust
#[tokio::test] async fn create_info_sends_headers_and_parses_status() { /* mock POST /webcast/room/create_info/, query params; expect body live_status 1, last_room_id_str "7724" -> Live/Some("7724"); assert received header origin/referer/cookie == passed */ }
#[tokio::test] async fn hashtag_list_parses_topic_catalog() { /* mock returns catalog JSON; assert studio/games lengths */ }
#[tokio::test] async fn create_room_posts_form_without_studio_only_fields() { /* mock returns valid room JSON; assert request body contains title/hashtag_id/age_restricted, not third_party/use_virtual_stream; result credentials + applied */ }
#[tokio::test] async fn finish_abnormal_posts_room_id() { /* assert body room_id=7724 and status_code 0 -> Ok */ }
#[tokio::test] async fn session_expired_maps_codes_2000_and_20003() { /* two mocks -> SessionExpired { code } */ }
#[tokio::test] async fn http_429_maps_rate_limited_with_retry_after() { /* header retry-after: 60, body msg -> RateLimited { retry_after: Some(60), .. } */ }
#[tokio::test] async fn invalid_json_and_missing_push_url_are_invalid_response() { /* => InvalidResponse */ }
#[tokio::test] async fn timeout_maps_to_timeout_without_retry() { /* with_base_and_timeout(..., 50ms) + delayed mock -> Timeout; expect call count 1 */ }
```

- [ ] **Step 2: Run tests to verify failure** — `cargo test --test api_client` — Expected: compile failure.

- [ ] **Step 3: Implement client** — Build one shared `send_form` private helper returning parsed JSON/body; disable redirects? no; do not enable reqwest cookie_store. Re-export client types in `tiktok/mod.rs`.

- [ ] **Step 4: Run tests and commit** — `cargo fmt && cargo test --test api_client tiktok::client` — Expected: pass. Commit: `feat: add tiktok webcast api client`.

---

### Task 5: Stream Quality and Encoder Guidance

**Files:**
- Create: `src/quality.rs`

**Interfaces:**
- `Orientation { Portrait, Landscape }` (derive Copy, Debug, Clone, PartialEq, Eq); `QualitySpec { key: &'static str, label: &'static str, short_side: u32, fps: u32, bitrate_kbps: u32 }` with `QUALITY_SPECS: &[QualitySpec]` exactly matching the spec table (AUTO 1080/60/6000, ORIGION 1080/60/6000, SD1 360/30/1200, SD2 540/30/2500, HD1 720/30/4000, FULL_HD1 1080/30/6000, pm_mt_video_720p60 720/60/4500, pm_mt_video_1080p60 1080/60/8000, ttlive_videoQuality_option_2k 1440/30/10000).
- `QualityOption { key: String, label: String, short_side: u32, fps: u32, bitrate_kbps: u32, width: u32, height: u32, orientation: Orientation, available: bool }`.
- `quality_options(resolution_names: &[(String, String)], candidate_resolutions: &[String], orientation: Orientation) -> Vec<QualityOption>`: ordered by `QUALITY_SPECS` first then unknown keys appended; known key uses table label (unless a response label exists? use table label for display; key preserved); unknown gets fallback 1080/30/6000 with response label; dimensions `long_side = round(short_side * 16 / 9)`, portrait = short×long, landscape = long×short; `available = candidates.is_empty() || key is AUTO/ORIGION || candidates.contains(key)`.
- `default_quality_index(options: &[QualityOption]) -> usize` (AUTO index else 0); `guidance_text(option: &QualityOption) -> String` = `"{width} × {height} ({orientation}) · {fps} fps · {bitrate_kbps} kbps CBR · keyframe 1s"` with orientation lowercase.

- [ ] **Step 1: Write failing tests** — ordering, candidate availability (SD1,SD2,HD1,FULL_HD1), `AUTO` available even if not in candidates, portrait HD1 720×1280, landscape HD1 1280×720, fallback unknown "WEIRD" with label, default index picks AUTO, exact guidance string `"720 × 1280 (portrait) · 30 fps · 4000 kbps CBR · keyframe 1s"`.
- [ ] **Step 2: Run tests to verify failure** — `cargo test quality` — Expected compile failure.
- [ ] **Step 3: Implement** and export `pub mod quality;` in `src/lib.rs`.
- [ ] **Step 4: Run tests and commit** — `cargo test quality` — Commit: `feat: add stream quality guidance`.

---

### Task 6: Bilingual i18n

**Files:**
- Create: `src/i18n/mod.rs`, `src/i18n/en.json`, `src/i18n/id.json`
- Modify: `src/lib.rs`

**Interfaces:**
- `pub fn tr(lang: Language, key: &str) -> &'static str` (returns key if missing).
- `pub fn trf(lang: Language, key: &str, args: &[(&str, &str)]) -> String` replacing `{name}` placeholders.
- `pub fn all_keys(lang: Language) -> Vec<&'static str>` (sorted); tables loaded once from `include_str!` with `OnceLock<HashMap<String, String>>`.
- Locale JSON files are flat `{ "key": "value" }`; include core keys used by later tasks (`app.name`, `common.cancel`, `common.retry`, `common.back`, `common.copy`, `common.quit`, `errors.session_expired`, `errors.rate_limited`, `errors.timeout`, `errors.network`, `errors.invalid_response`, `errors.api_error`, `errors.config_save`, `toast.copied_key`, `toast.copied_server`, `toast.copied_url`, `toast.copied_guidance`, `screen.too_small`, `session.title`, `setup.title`, `credentials.title`); later tasks add keys to both files.

- [ ] **Step 1: Write failing tests in `src/i18n/mod.rs`**: `locale_tables_have_identical_nonempty_keys`, `english_and_indonesian_app_name_defined`, `trf_replaces_placeholders` (`trf(Language::En, "test.count", &[("count", "3")])` after adding test key? use `toast.copied_key` no args; add key `test.count`: `"3"`? Instead test `trf` on `errors.rate_limited`? Prefer add `{count}` key `setup.title_counter` = `"{count}/100"` in both locales and assert `"3/100"` for En and `"3/100"` for Id), `missing_key_falls_back_to_key`.
- [ ] **Step 2: Run tests to verify failure** — `cargo test i18n` — Expected compile failure.
- [ ] **Step 3: Implement** `tr`, `trf`, locale loading; export `pub mod i18n;` in library.
- [ ] **Step 4: Run tests and commit** — `cargo test i18n` — Commit: `feat: add english and indonesian localization`.

---

### Task 7: Browser Profile Discovery, Cookie Import, and Session Verification

**Files:**
- Create: `src/session/mod.rs`, `src/session/discover.rs`, `src/session/cookies.rs`, `src/session/verify.rs`
- Modify: `src/lib.rs`

**Interfaces:**
- `BrowserKind { Firefox, Chrome, Chromium }` with `label() -> &'static str`; `SessionSource { id: String, browser: BrowserKind, profile_name: String, profile_dir: PathBuf, cookie_db: PathBuf }` with `label() -> String` (`"{browser} — {profile_name}"`, using display profile name or dir name captured in `profile_name`); ids: `firefox:{dir_name}`, `chrome:{dir_name}`, `chromium:{dir_name}`.
- `discover_sources() -> Vec<SessionSource>` (OS default dirs, sorted Firefox then Chrome then Chromium, stable profile order from config files); `discover_sources_in(firefox_dirs: &[PathBuf], chrome_dirs: &[PathBuf], chromium_dirs: &[PathBuf]) -> Vec<SessionSource>` (testable; missing dirs ignored; skip profiles whose cookie DB file does not exist).
  - Firefox: parse `<dir>/profiles.ini` sections with `Name=` and `Path=` (`IsRelative=1` → relative to dir); cookie DB `<profile_dir>/cookies.sqlite`.
  - Chrome/Chromium: read `<user_data_dir>/Local State` JSON `profile.info_cache` keys as dir names and `.name` as display name; cookie DB `<user_data_dir>/<dir>/Network/Cookies` else `<user_data_dir>/<dir>/Cookies`; if `Local State` missing but `<user_data_dir>/Default` exists, include it.
  - OS defaults via `cfg(target_os)`: Linux `~/.mozilla/firefox`, `~/.config/google-chrome`, `~/.config/chromium`; macOS `~/Library/Application Support/Firefox`, `.../Google/Chrome`, `.../Chromium`; Windows `%APPDATA%\Mozilla\Firefox`, `%LOCALAPPDATA%\Google\Chrome\User Data`, `%LOCALAPPDATA%\Chromium\User Data`.
- `SessionCookies { header: String }` with manual `Debug` printing `SessionCookies([REDACTED])`; `#[derive(Clone, PartialEq, Eq)]`.
- `SessionError { NoCookies, Extraction(String) }` (thiserror, PartialEq); `VerifyError { Api(ApiError), Session(SessionError) }` (thiserror, From both, PartialEq).
- `build_cookie_header(cookies: &[cookie_scoop::Cookie]) -> String`: keep non-empty value and domain equal `tiktok.com` or ending `.tiktok.com` (case-insensitive, leading dot ignored), output `name=value` joined with `"; "` in input order.
- `async fn load_cookies(source: &SessionSource) -> Result<SessionCookies, SessionError>` using `cookie_scoop::{get_cookies, GetCookiesOptions, BrowserName, ChromiumBrowser}`: `GetCookiesOptions::new("https://www.tiktok.com").origins(vec!["https://www.tiktok.com".into(), "https://webcast.tiktok.com".into()])`; Firefox `.browsers([Firefox]).firefox_profile(cookie_db_path)`; Chrome `.browsers([Chrome]).chrome_profile(cookie_db_path)`; Chromium `.browsers([Chrome]).chromium_browser(ChromiumBrowser::Chromium).chrome_profile(cookie_db_path)`; pass the cookie DB path string as selector (fall back to profile dir/name only if the crate rejects a DB path). Empty header → `NoCookies`; warnings that produce no cookies → `Extraction(warnings.join("; "))`.
- `SourceStatus { Checking, Verified { live_status: LiveStatus, last_room_id: Option<String> }, NotLoggedIn, Expired, Error(String) }`; `VerifiedSession { source: SessionSource, cookies: SessionCookies, live_status: LiveStatus, last_room_id: Option<String>, account_handle: Option<String> }`.
- `async fn resolve_account_handle(cookie_header: &str, base: &str) -> Option<String>` best-effort (5 s timeout GET `{base}/passport/web/account/info/?aid=1988` with cookie header; parse `data.user.unique_id` / `data.unique_id` / `data.uniqueId`, return cleaned non-empty handle; any error/unknown shape → None). Call with `base = "https://www.tiktok.com"` inside `verify_session` only after `create_info` succeeds; failures never fail verification. Test via wiremock in `tests/session_verify.rs` (`handle_parsed_when_present`, `identity_failure_returns_none_without_failing`).
- `async fn verify_session(client: &TikTokClient, source: SessionSource) -> Result<VerifiedSession, VerifyError>` (loads cookies, calls `create_info`, then best-effort identity); `async fn check_source(client: &TikTokClient, source: &SessionSource) -> SourceStatus` (maps NoCookies → NotLoggedIn, SessionExpired → Expired, other errors → Error(message); success → Verified).

- [ ] **Step 1: Write failing unit tests**:
  - `discovers_firefox_and_chrome_profiles_from_fixture_dirs` using `tempfile::tempdir`: create `firefox/profiles.ini` with Profile0/Profile1, `profile-a/cookies.sqlite`, `profile-b/cookies.sqlite`; Chrome `Local State` with two profiles and cookie DBs (one `Network/Cookies`, one legacy `Cookies`); Chromium `Default/Network/Cookies`; assert count, IDs, labels, cookie_db paths, order.
  - `cookie_header_filters_domains_and_empty_values` using `cookie_scoop::Cookie` values: keeps `.tiktok.com`/`www.tiktok.com`, rejects `example.com`/`not-tiktok.com`/empty; assert exact `"sessionid=abc; sid_tt=def"`.
  - `session_cookies_debug_is_redacted` (format does not contain `"supersecret"`).
  - `empty_dirs_yield_no_sources`.
  - `check_source_maps_api_and_cookie_errors` using `TikTokClient::with_base` + wiremock? Put integration test in `tests/session_verify.rs`: mock 2000 → Expired; mock valid → Verified; and fake SessionSource pointing to missing DB → NotLoggedIn/Error.
- [ ] **Step 2: Run tests to verify failure** — `cargo test session` — Expected compile failure.
- [ ] **Step 3: Implement discovery, cookies, verify** — export `pub mod session;`; keep profile discovery pure and fs-injectable for tests.
- [ ] **Step 4: Run tests and commit** — `cargo test session --test session_verify` — Commit: `feat: discover browser profiles and verify sessions`.

---

### Task 8: Clipboard with OSC 52 Fallback

**Files:**
- Create: `src/clipboard.rs`
- Modify: `src/lib.rs`

**Interfaces:**
- `CopyMethod { System, Osc52 }`; `ClipboardError(String)` (thiserror).
- `pub fn osc52_sequence(text: &str) -> String` returns `"\x1b]52;c;{base64}\x1b\\"` using standard base64 of UTF-8 text.
- `pub trait ClipboardSink { fn system(&mut self, text: &str) -> Result<(), String>; fn osc52(&mut self, sequence: &str) -> Result<(), String>; }`
- `pub fn copy_text_with<S: ClipboardSink>(sink: &mut S, text: &str) -> Result<CopyMethod, ClipboardError>`: try system; on error try osc52; both fail → `ClipboardError`.
- `pub fn copy_to_clipboard(text: &str) -> Result<CopyMethod, ClipboardError>` using `RealClipboard` (arboard `Clipboard::new().and_then(set_text)`; OSC52 writes sequence to stdout and flushes).

- [ ] **Step 1: Write failing tests**: `osc52_encodes_utf8_base64` (`"abc"` → `"\x1b]52;c;YWJj\x1b\\"`; `"é"` base64 correct), `falls_back_to_osc52_when_system_fails`, `returns_error_when_both_fail`, `system_success_does_not_call_osc52` (fake sink flags).
- [ ] **Step 2: Run tests to verify failure** — `cargo test clipboard` — Expected compile failure.
- [ ] **Step 3: Implement** and export module.
- [ ] **Step 4: Run tests and commit** — `cargo test clipboard` — Commit: `feat: add clipboard with osc52 fallback`.

---

### Task 9: App State Machine, Commands, and Events

**Files:**
- Create: `src/events.rs`, `src/app.rs`
- Modify: `src/lib.rs` (also add any new locale keys to both i18n files)

**Interfaces:**
- `events.rs`:
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyTarget { StreamKey, ServerUrl, CombinedUrl, EncoderGuidance }

#[derive(Debug, Clone)]
pub enum AppCommand {
  CheckSources { task_id: u64 },
  VerifySource { task_id: u64, source: SessionSource },
  LoadTopics { task_id: u64, cookie: String },
  CreateRoom { task_id: u64, cookie: String, request: CreateRoomRequest },
  RefreshStatus { task_id: u64, cookie: String },
  EndStream { task_id: u64, cookie: String, room_id: String },
  Copy { label: CopyTarget, text: String },
  SaveConfig,
}

#[derive(Debug)]
pub enum AppEvent {
  SourcesChecked { task_id: u64, results: Vec<(SessionSource, SourceStatus)> },
  SessionVerified { task_id: u64, result: Result<VerifiedSession, VerifyError> },
  TopicsLoaded { task_id: u64, result: Result<TopicCatalog, ApiError> },
  RoomCreated { task_id: u64, result: Result<RoomResult, ApiError> },
  StatusRefreshed { task_id: u64, result: Result<RoomInfo, ApiError> },
  StreamEnded { task_id: u64, result: Result<(), ApiError> },
  CopyFinished { label: CopyTarget, result: Result<CopyMethod, ClipboardError> },
}
```
- `app.rs`: `Screen { Session, Setup, Credentials }`; `TopicTarget { Topic, GameTag }`; `TopicPickerState { target, tab: TopicTab, query: String, selected: usize }`; `Overlay { None, TopicPicker(TopicPickerState), Settings, ConfirmEnd { room_id: String }, ConfirmQuit, Help, Error(String) }`; `ToastKind { Info, Success, Warning, Error }`; `Toast { kind, message }`; `TitleError { Empty, TooLong(usize) }`; `BroadcastForm { title: TextInput, topic: Option<Topic>, game_tag: Option<GameTag>, age_restricted_18: bool, orientation: Orientation }` with `validate_title() -> Result<String, TitleError>` (trim; empty → Empty; `chars().count() > 100` → TooLong) and `to_request(title: String) -> CreateRoomRequest`; `LiveRoom { result: RoomResult, existing: bool, live_status: LiveStatus }`; `SourceEntry { source: SessionSource, status: SourceStatus }`.
- `App` public fields for rendering: `config: Config, screen: Screen, overlay: Overlay, sources: Vec<SourceEntry>, selected_source: usize, active_session: Option<VerifiedSession>, topics: Option<TopicCatalog>, form: BroadcastForm, form_error: Option<TitleError>, room: Option<LiveRoom>, selected_quality: usize, reveal_key: bool, setup_focus: usize, toast: Option<Toast>, busy: bool, quit: bool`; private `next_task_id: u64` (start 1), pending ids per request kind, `was_live_before_create: bool`.
- Methods:
  - `new(config) -> Self` (Screen::Session, default form, no errors); `task_command_check_sources(&mut self) -> AppCommand` (marks existing rows Checking, starts pending task id); `select_highlighted_source(&mut self) -> Option<AppCommand>` (bounds-check; clears `active_session`, `topics`, `room` immediately; marks that row Checking; returns VerifySource with new task id); `handle_event(&mut self, event: AppEvent) -> Vec<AppCommand>` (ignores stale task ids; SourcesChecked sets rows and selects `last_source` row if matching else 0; SessionVerified Ok sets source Verified, stores session, updates `config.last_source = source.id`, resets form when the verified source id differs from the previous session source, screen Setup, triggers LoadTopics + SaveConfig; Err clears active session/topics, marks row Expired for `VerifyError::Api(SessionExpired{..})`, NotLoggedIn for `SessionError::NoCookies`, else Error(msg), stays Session, sets Error overlay; TopicsLoaded Ok stores catalog, Err sets Error overlay; RoomCreated Ok stores LiveRoom with `existing = was_live_before_create`, sets live status Live, screen Credentials, selected_quality = default_quality_index, overlay None, busy false; Err sets Error overlay, busy false, stays Setup; StatusRefreshed Ok updates room.live_status and active_session live status, Err sets toast/Error; StreamEnded Ok sets status Offline on room/session/source and toast, Err sets Error overlay; CopyFinished Ok sets localized toast, Err Error overlay).
  - `validate_and_submit(&mut self) -> Option<AppCommand>` (sets `form_error`; requires active_session; sets busy and pending create; records `was_live_before_create` from active session live status; returns CreateRoom with cookie + `form.to_request(trimmed)`); `view_current_room(&mut self) -> Option<AppCommand>` (requires active_session; uses trimmed title or `"Live"`; marks `was_live_before_create = true`); `refresh_status(&mut self) -> Option<AppCommand>`; `reload_topics(&mut self) -> Option<AppCommand>` (requires active_session; emits LoadTopics with new task id); `request_end_current(&mut self)` sets `ConfirmEnd { room_id }` from room; `request_end_existing(&mut self)` sets `ConfirmEnd` from active session `last_room_id`; `confirm_end(&mut self) -> Option<AppCommand>` emits `EndStream` with overlay's room_id and active cookie, closes overlay, sets busy; `copy(&mut self, CopyTarget) -> Option<AppCommand>` (requires room; StreamKey/ServerUrl/CombinedUrl from credentials; EncoderGuidance from selected quality guidance_text or empty fallback; label + text in `AppCommand::Copy`); `open_topic_picker(TopicTarget)` (tab = Games for GameTag else Studio, selected 0, query ""); `picker_items(&self) -> Vec<TopicSearchItem>`; `move_picker_selection(i32)` (clamped); `set_picker_tab(TopicTab)` (resets selected 0); `push_picker_char(char)`/`pop_picker_char()` (resets selected 0); `select_picker_item(&mut self)` (Topic item sets form.topic; Game item sets form.game_tag and if form.topic is None sets fallback via `topic_by_id(first hashtag id)`; closes overlay); `close_overlay()`; `back_to_session(&mut self)` (clears active_session/topics/room, screen Session, overlay None); `cycle_quality(&mut self, delta: i32)` (clamped over selected_quality_options len); `set_toast(&mut self, kind: ToastKind, message: String)`; `set_language`/`set_theme` mutate config and return `SaveConfig`; `toggle_reveal`, `toggle_age`, `toggle_orientation`, `request_quit` (ConfirmQuit if live room else quit=true), `confirm_quit`; `selected_quality_options(&self) -> Vec<QualityOption>`, `selected_quality(&self) -> Option<QualityOption>`; `live_status(&self) -> Option<LiveStatus>`.
  - i18n messages: use `tr`/`trf` with `config.language` for toasts/errors; error messages include API text but never cookies/keys.

- [ ] **Step 1: Write failing tests in `src/app.rs`**: `title_validation_counts_unicode_chars_and_trims` (100 emoji ok, 101 TooLong, whitespace Empty), `last_source_preselects_row_without_auto_using_session`, `selecting_source_clears_previous_active_session`, `failed_verification_leaves_no_active_session_and_marks_expired`, `stale_verify_result_is_ignored`, `topics_loaded_populates_catalog`, `successful_verify_requests_topics_and_persists_config`, `successful_switch_resets_form_for_new_account`, `reload_topics_emits_load_topics_with_active_cookie`, `back_to_session_clears_active_session`, `room_created_sets_credentials_and_quality_default`, `room_create_validates_title_before_sending`, `confirm_end_only_sends_after_confirmation` (overlay set but no command until `confirm_end`), `end_stream_failure_keeps_live_status_and_success_marks_offline`, `copy_targets_return_expected_text` (stream key, server, combined, guidance), `game_selection_sets_fallback_topic_from_catalog_without_overwriting_existing`, `language_and_theme_changes_return_save_config`, `quit_with_live_room_requires_confirmation`. Build small helper constructors for fake `SessionSource`, `VerifiedSession`, `RoomResult` with unrealistic test strings.
- [ ] **Step 2: Run tests to verify failure** — `cargo test app` — Expected compile failure.
- [ ] **Step 3: Implement `events.rs` and `app.rs`** — no I/O inside App; all network/clipboard/file work is expressed as commands/events.
- [ ] **Step 4: Run tests and commit** — `cargo test app` — Commit: `feat: add app state machine and commands`.

---

### Task 10: UI Foundation (Theme, Layout, Snapshots, Too-Small Guard)

**Files:**
- Create: `src/ui/mod.rs`, `src/ui/theme.rs`, `src/ui/widgets.rs`, `tests/ui_snapshots.rs`, `tests/snapshots/`
- Modify: `src/lib.rs`

**Interfaces:**
- `ui::theme`: `ColorDepth { TrueColor, Ansi256, Monochrome }`; `detect_color_depth() -> ColorDepth`; `color_depth_from(no_color: bool, colorterm: Option<&str>) -> ColorDepth` (`NO_COLOR` → Monochrome; COLORTERM `truecolor`/`24bit` → TrueColor; else Ansi256); `Palette { background, surface, border, border_focus, text, muted, accent, success, warning, error: Color }`; `palette(mode: config::Theme, depth: ColorDepth) -> Palette`. Dark RGB: bg `#0B0F14`, surface `#111821`, border `#2A3644`, border_focus `#4FD1C5`, text `#E6EDF3`, muted `#8B98A5`, accent `#4FD1C5`, success `#34D399`, warning `#FBBF24`, error `#F87171`. Light RGB: bg `#F5F7FA`, surface `#FFFFFF`, border `#D7DEE7`, border_focus `#0F766E`, text `#111827`, muted `#6B7280`, accent `#0F766E`, success `#047857`, warning `#B45309`, error `#B91C1C`. For `Ansi256` use indexed approximations (no `Color::Rgb`); for `Monochrome` use only `Color::Reset`/`Color::Gray`/`Color::White` plus modifiers.
- `ui::widgets`: `modal_area(area: Rect, width: u16, height: u16) -> Rect` (centered, clamped to area), card/block helper, key-hint helper.
- `ui`: `pub fn render(frame: &mut Frame, app: &App)` — if area < 80×24 render centered too-small message (localized `screen.too_small`) and return; otherwise chrome header (1 line: app name, active source label or "No session", screen title), main content area, footer key hints (1 line, per screen/overlay). For now screens show placeholder text until Tasks 11–12 replace render functions. `pub fn render_to_string(app: &App, width: u16, height: u16) -> String` using `ratatui::backend::TestBackend` + `Terminal::draw`, returning lines trimmed of trailing spaces joined by `\n`.
- Snapshot helper in `tests/ui_snapshots.rs`: `assert_snapshot(name, actual)` reads `tests/snapshots/{name}.txt`; if env `UPDATE_SNAPSHOTS=1` writes the file; otherwise asserts equality with diff message. Use fake test data only, never real keys.

- [ ] **Step 1: Write failing tests**: theme palette tests (`dark_and_light_palettes_differ`, `ansi256_never_uses_rgb`, `monochrome_uses_no_rgb_or_indexed`), `color_depth_from` cases, `modal_area_clamps_small_areas`, snapshot tests `too_small_60x20_shows_resize_message`, `header_footer_120x40`, and `renders_without_panic_at_tiny_sizes` (loop widths 1..120, heights 1..40 with `render_to_string`).
- [ ] **Step 2: Run tests to verify failure** — `cargo test ui` — Expected compile failure.
- [ ] **Step 3: Implement theme/widgets/render**; export `pub mod ui;`. Generate first snapshots with `UPDATE_SNAPSHOTS=1 cargo test --test ui_snapshots`, inspect files for neatness/no secrets, then rerun without env.
- [ ] **Step 4: Run tests and commit** — `cargo fmt && cargo test ui --test ui_snapshots` — Commit: `feat: add tui foundation and snapshot harness`.

---

### Task 11: Session Screen, Topic Picker, and Key Input Core

**Files:**
- Create: `src/ui/screens/mod.rs`, `src/ui/screens/session.rs`, `src/ui/overlays/mod.rs`, `src/ui/overlays/topic_picker.rs`, `src/ui/input.rs`
- Modify: `src/ui/mod.rs`, `tests/ui_snapshots.rs`, `src/i18n/en.json`, `src/i18n/id.json`

**Interfaces:**
- `ui::screens::session::render(frame, area, app)` — header title, guidance when sources empty (`r` rescan), list rows with selection highlight, browser label, status badge with symbols (`… Checking`, `● Verified`, `○ Not logged in`, `! Expired`, `! Error`), live badge (`LIVE`) when verified live, account/status detail (show `active_session.account_handle` when present, else source label); footer hints include Enter use, r rescan, s settings, ? help, q quit.
- `ui::overlays::topic_picker::render(frame, area, app)` — centered modal (~70% width, 70% height) with title per target, search input showing query, tab bar (Studio / General / Games) with active tab highlight, filtered item list with highlight and scroll window around selected, match count, key hints (type to search, Tab tab, Enter select, Esc cancel). Uses `app.picker_items()`.
- `ui::input::handle_key(app: &mut App, key: KeyEvent) -> Vec<AppCommand>`:
  - global (only when focus is not a text input, i.e. not Title or TopicPicker search): `?` opens Help, `s` opens Settings, `q`/`Ctrl+C` request_quit; Esc closes non-confirm overlays or goes back (overlay close → None).
  - Session: Up/Down adjust `selected_source` clamped, Enter `select_highlighted_source()`, `r` `task_command_check_sources()`.
  - TopicPicker: chars (non-control, no modifiers except Shift) `push_picker_char`, Backspace `pop_picker_char`, Tab/BackTab cycle tab, Up/Down `move_picker_selection`, PgUp/PgDn by 10, Home/End, Enter `select_picker_item()`, Esc `close_overlay()`.
  - Help/Settings/Confirm overlays: handled in Task 12; Task 11 handles Esc close.
- Add locale keys for session/topic picker strings in both `en.json` and `id.json` (parity test must pass).

- [ ] **Step 1: Write failing tests**:
  - Snapshot tests in `tests/ui_snapshots.rs`: `session_mixed_120x40`, `session_mixed_80x24`, `session_no_sources_id`, `topic_picker_games_120x40`, `topic_picker_search_en`. Assert specific substrings like `Firefox — default-release`, `Chrome — Default`, `Verified`, `Not logged in`, and Indonesian empty-state string.
  - Input tests in `src/ui/input.rs` `#[cfg(test)]`: `enter_on_session_emits_verify_command_with_new_task_id`, `typing_in_topic_picker_filters_items_without_sending_commands`, `tab_cycles_picker_tabs`, `escape_closes_topic_picker_without_selection`.
- [ ] **Step 2: Run tests to verify failure** — `cargo test ui_snapshots input` — Expected compile failure.
- [ ] **Step 3: Implement rendering + input core**; render overlays above screen in `ui::render`; generate snapshots with `UPDATE_SNAPSHOTS=1`, inspect, rerun normally.
- [ ] **Step 4: Run tests and commit** — `cargo test ui_snapshots input` — Commit: `feat: render session screen and topic picker`.

---

### Task 12: Setup, Credentials, Overlays, and Full Key Handling

**Files:**
- Create: `src/ui/screens/setup.rs`, `src/ui/screens/credentials.rs`, `src/ui/overlays/settings.rs`, `src/ui/overlays/confirm.rs`, `src/ui/overlays/help.rs`, `src/ui/overlays/error.rs`
- Modify: `src/ui/mod.rs`, `src/ui/input.rs`, `tests/ui_snapshots.rs`, `src/ui/theme.rs` (only if needed), `src/i18n/{en,id}.json`

**Interfaces:**
- `setup::render(frame, area, app)`: two columns ≥100 cols (form card left, session/account + orientation/encoder notes right), single stacked below 100; live banner when `app.live_status().is_some_and(|s| s.is_live())` showing room id and hints (`Enter` view current room, `e` end current stream); fields: Title (with cursor rendered, counter `n/100`), Topic (`title (id)` or "None"; if `app.topics.is_none()` show loading/retry hint), Game tag (optional), Age restriction segmented Off/18+ with unverified note, Orientation segmented Portrait/Landscape, Create/View Current Room button, Switch Session button; inline title error from `app.form_error`; busy spinner when `app.busy`.
- `credentials::render(frame, area, app)`: two columns ≥100 (left RTMP Credentials card: Server URL, Stream Key masked `•••` unless `app.reveal_key`, Combined URL, Room ID; right Live Status & Applied Settings card: LIVE/OFFLINE badge, existing-room banner if `room.existing`, applied rows with ✓/⚠/— for Topic/Title/Age/Game tag using `FieldStatus`, encoder guidance with selected quality option and available marker); stacked below 100; footer hints (`c/u/f/g/v/r/e/a/[/]/s/?/q`). Key display uses wrapping/truncation without panic; secret values never logged.
- Overlays: `settings` (Language English/ID, Theme Dark/Light, selection hints, Esc close), `confirm` (End Stream confirmation with room id; Confirm Quit when live; Enter/y confirm, Esc cancel), `help` (all keybindings per screen), `error` (message + close hint; Enter/Esc closes, underlying form/state is preserved so user can retry with the normal action).
- Input mapping for Setup: Tab/BackTab/Up/Down adjust `setup_focus` (0 Title, 1 Topic, 2 Game tag, 3 Age, 4 Orientation, 5 Create/View Current Room, 6 Switch Session); when focus 0 route text editing keys/paste to `form.title` and clear `form_error` (global shortcuts disabled while typing); Space/Left/Right toggle age/orientation or cycle focus values; Enter on Topic/Game tag opens picker, on Create calls `validate_and_submit()`, on Create while already live calls `view_current_room()` (button label switches), on Switch Session calls `back_to_session()`; `r` reloads topics via `reload_topics()` when `topics.is_none()`; `e` on Setup with live session calls `request_end_existing()`.
- Input mapping for Credentials: `c`/`u`/`f`/`g` call `app.copy(StreamKey/ServerUrl/CombinedUrl/EncoderGuidance)`, `v` toggle reveal, `r` refresh_status, `e` request_end_current, `a` back_to_session, `[`/`]` cycle quality via `cycle_quality(-1/+1)`, `s` settings, `?` help, `q` request_quit; Enter in ConfirmEnd calls `confirm_end()`; Esc closes overlays.
- Settings overlay: `l` toggles language, `t` toggles theme (each returns SaveConfig), Esc closes. Help/Confirm quit: Enter/y confirm quit, Esc cancel.

- [ ] **Step 1: Write failing tests**:
  - Snapshot tests: `setup_120x40_en`, `setup_80x24_id`, `setup_live_banner_120x40`, `credentials_live_120x40_en_masked` (assert key text NOT present while masked, `•••` present), `credentials_revealed_120x40`, `credentials_warnings_80x24_id` (assert `⚠` unverified warnings), `credentials_light_120x40`, `confirm_end_modal_120x40`, `settings_modal_id`, `help_modal_en`, `error_modal_en`.
  - Input tests: `credentials_c_copies_stream_key_command`, `credentials_e_opens_confirm_before_ending`, `confirm_end_enter_emits_end_stream`, `setup_enter_on_topic_opens_picker`, `typing_in_title_edits_without_command`, `settings_toggles_language_and_returns_save_config`, `left_right_change_quality_selection_clamped`, `setup_live_enter_views_current_room`.
- [ ] **Step 2: Run tests to verify failure** — `cargo test ui_snapshots input app` — Expected compile failure.
- [ ] **Step 3: Implement screens, overlays, and input mappings**; add locale keys both files; generate snapshots with `UPDATE_SNAPSHOTS=1`, inspect for alignment/no secrets, rerun normally.
- [ ] **Step 4: Run tests and commit** — `cargo test` — Commit: `feat: render setup, credentials, and overlays`.

---

### Task 13: Runtime Wiring, CLI Flags, README, and Live Smoke

**Files:**
- Create: `src/runtime.rs`, `README.md`, `tests/cli.rs`
- Modify: `src/main.rs`, `src/lib.rs` (export runtime only if needed)

**Interfaces:**
- `runtime::status_refresh_due(last: Option<Instant>, now: Instant) -> bool` true when `last` is None or elapsed ≥15 s.
- `runtime::spawn_command(command: AppCommand, client: Arc<TikTokClient>, tx: UnboundedSender<AppEvent>)`:
  - CheckSources: `spawn_blocking(discover_sources)` then `check_source` per source sequentially; send `SourcesChecked { task_id, results }`.
  - VerifySource: `verify_session(&client, source).await`; send `SessionVerified`.
  - LoadTopics/CreateRoom/RefreshStatus/EndStream: call corresponding client method; send matching event; clone cookie string only for request duration.
  - Copy: `spawn_blocking` `copy_to_clipboard`; send `CopyFinished`.
- `main.rs`: parse args manually: `--help` prints usage + keybindings summary and exits 0; `--version` prints `env!("CARGO_PKG_VERSION")` and exits 0; unknown arg prints error to stderr and exits 2. Otherwise install panic hook that calls `ratatui::restore()` then original hook; call `ratatui::init()` to get `DefaultTerminal`; create multi-thread tokio runtime; create `(event_tx, event_rx)` unbounded channel; `App::new(Config::load())`; dispatch `task_command_check_sources()`; enable bracketed paste (`crossterm::event::EnableBracketedPaste`) and disable on exit; event loop: draw `ui::render`, drain `event_rx` and apply `handle_event` + dispatch returned commands, poll crossterm events every 100 ms (handle `KeyEventKind::Press`, `Event::Paste` routed to focused title input, resize triggers redraw), auto-refresh status on Credentials when live, no overlay, and `status_refresh_due`, break when `app.quit`; handle `SaveConfig` by calling `app.config.save()`, on error calling `app.set_toast(ToastKind::Warning, tr(app.config.language, "errors.config_save"))` (key added to both locale files); restore terminal with `ratatui::restore()` even on error.
- `tests/cli.rs`: run the binary (`env!("CARGO_BIN_EXE_tiktok-stream-key-cli")`) with `--help` (status success, stdout contains `Usage:` and `--version`? just Usage + keybindings), `--version` (contains `env!("CARGO_PKG_VERSION")`), unknown `--bogus` (status 2, stderr mentions unknown option).
- Unit tests in `runtime.rs`: `status_refresh_due_false_before_15s_and_true_at_15s`; optionally mock test `verify_command_emits_session_verified` with wiremock + channels using a temp SessionSource pointing to nonexistent DB? Simpler test `check_sources_emits_empty_results_when_no_browsers` is env-dependent; skip; client/session tests already cover API. Keep pure helper test + CLI tests.
- `README.md`: project overview, features, requirements, build (`cargo build --release` binary path), run (`cargo run`), session sources (Firefox/Chrome/Chromium logged-in requirement), keybindings table (Session, Setup, TopicPicker, Credentials, global), settings/config path, privacy (no cookies persisted), API caveats (topic verified; title/age/game tag sent but show warnings when unconfirmed; resolution is guidance only), development/testing commands, cross-platform note (full execution verified on Linux; macOS/Windows supported by design via cookie-scoop/arboard/directories but not executed here), troubleshooting (no session, locked browser/keyring, expired session, terminal <80×24), manual live smoke steps.

- [ ] **Step 1: Write failing tests** in `src/runtime.rs` and `tests/cli.rs`.
- [ ] **Step 2: Run tests to verify failure** — `cargo test runtime --test cli` — Expected compile failure or CLI missing flags.
- [ ] **Step 3: Implement runtime, main loop, and README**; ensure terminal restore on error/panic and bracketed paste cleanup.
- [ ] **Step 4: Run gates and manual live smoke**
  - `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` — Expected: all pass.
  - Manual smoke (needs TikTok logged in Firefox): run `cargo run`, select Firefox profile, confirm verified, pick Studio topic, create room, confirm credentials shown/copied, refresh status, end stream, confirm offline; verify no files with cookies/keys exist under config dir. If the Firefox session is expired, stop and report the blocker rather than weakening tests.
- [ ] **Step 5: Commit** — Commit: `feat: wire runtime event loop and document cli`.
