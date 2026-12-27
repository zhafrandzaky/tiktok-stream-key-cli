# Contributing

Thanks for considering a contribution to TikTok Live Studio CLI.

## Development Setup

Requirements:

- Rust toolchain (1.85+; developed with cargo 1.99, edition 2021)
- A desktop browser profile logged in to TikTok for manual/live testing

```bash
git clone https://github.com/zhafrandzaky/tiktok-stream-key-cli.git
cd tiktok-stream-key-cli
cargo build
cargo run -- --help
```

## Before Submitting a Change

Run all gates locally:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

- Add or update tests for behavior changes (unit tests for pure logic, wiremock tests for HTTP behavior, snapshot tests for UI changes).
- If you intentionally change the TUI layout/copy, regenerate snapshots and inspect the diff:

  ```bash
  UPDATE_SNAPSHOTS=1 cargo test --test ui_snapshots
  ```

- Keep user-facing copy localized in both `src/i18n/en.json` and `src/i18n/id.json`; the parity test enforces matching keys.
- Do not add `third_party` or `use_virtual_stream` to TikTok request forms (they trigger API error `20800`).
- Live tests that create a TikTok room must end it immediately with `finish_abnormal`.

## Secrets and Privacy Rules

- Never commit cookies, `sessionid` values, browser profile databases, storage-state files, stream keys, or `config.toml`.
- Never log or display cookie values or stream keys in error messages, tests, or snapshots; use redacted `Debug` implementations and fake test values.
- Screenshots/logs attached to issues or PRs must be redacted.

## Commit Convention

Use Conventional Commits:

```text
feat: add stream quality presets
fix: validate numeric status_code in finish_abnormal
docs: update troubleshooting guide
test: cover session switching race
chore: update dependencies
```

Keep commits focused; explain the why in the body when it is not obvious.

## Pull Requests

- Describe the user-visible change and link the related issue if any.
- List the verification commands you ran and their results.
- Include before/after snapshots for UI changes.
- Confirm the checklist in `.github/pull_request_template.md`.
- By contributing, you agree that your contributions are licensed under the MIT License in `LICENSE`.

## Reporting Security Issues

Do not open a public issue for vulnerabilities or leaked secrets. Follow `SECURITY.md` instead.
