# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- GitHub Actions CI workflow (`.github/workflows/ci.yml`) running `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` on pushes and pull requests to `main`.
- Branch ruleset `main-protection` on `main`: pull requests required (0 approvals), required CI check `test`, force-push and deletion blocked, repository-admin bypass for emergencies.
- Community files: MIT `LICENSE`, `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, and GitHub issue/PR templates.

## [0.1.0] - 2026-12-28

### Added

- Full-screen Rust TUI (ratatui/crossterm) with dark/light themes and English/Bahasa Indonesia localization.
- Browser session picker for Firefox, Chrome, and Chromium profiles with in-memory cookie import via `cookie-scoop`, verification status badges, and account switching that replaces the active session.
- Broadcast setup form with title validation (1–100 Unicode characters), searchable topic picker (studio topics, general topics, game tags), optional game tag, age restriction, and portrait/landscape orientation.
- Direct TikTok Webcast API integration: session verification (`create_info`), topic catalog (`hashtag/list`), room creation (`create`), and stream end (`finish_abnormal`), with strict `status_code` validation and typed error mapping.
- RTMP credentials screen with masked/revealable stream key, server URL, combined URL, room ID, clipboard copy (`arboard` + OSC 52 fallback), live status refresh, and confirmed end-stream flow.
- Honest applied-settings reporting: topics confirmed in API responses show ✓; title, age restriction, and game tag show localized ⚠ unverified warnings when TikTok does not confirm them.
- Generic encoder guidance derived from `resolution_name` / `candidate_resolution`, with quality selection (`[`/`]`).
- Responsive layout: two columns at ≥100 columns, scrollable single-column stacks with `PgUp`/`PgDn` at 80–99 columns, and a resize message below 80×24.
- Rate-limit handling that shows `Retry-After` and suppresses further API requests during the cooldown.
- Config persistence for language, theme, and last source id only (0600 on Unix); cookies and stream keys are never written to disk or logs.
- Test suite: 123 tests covering unit logic, wiremock HTTP integration, session verification, CLI flags, and golden TUI snapshots; `cargo fmt` and `cargo clippy -D warnings` clean.
- Documentation: README, design spec, implementation plan, MIT LICENSE, SECURITY, CONTRIBUTING, CODE_OF_CONDUCT, CHANGELOG, and GitHub issue/PR templates.

### Fixed

- Missing/non-numeric `status_code` responses are rejected instead of treated as confirmed success.
- Inputs are gated while a create/end request is in flight to prevent duplicate submits and orphan live rooms.
- Stale status refresh responses can no longer revert a confirmed end back to LIVE.
- Game tag can be cleared from Setup (`Del`) or from the Topic Picker (`Backspace` on an empty query).
- Hardcoded English warning/validation copy in the Indonesian UI is now localized.

[Unreleased]: https://github.com/zhafrandzaky/tiktok-stream-key-cli/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/zhafrandzaky/tiktok-stream-key-cli/releases/tag/v0.1.0
