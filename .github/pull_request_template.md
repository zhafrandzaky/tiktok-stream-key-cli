## Summary

Describe what this PR changes and why.

## Related issue

Closes #<!-- issue number -->

## Type of change

- [ ] Bug fix (`fix:`)
- [ ] New feature (`feat:`)
- [ ] Refactor / cleanup (`refactor:`)
- [ ] Documentation (`docs:`)
- [ ] Tests / CI / chore (`test:`, `chore:`, `ci:`)

## Testing

Commands run locally and results (CI job `test` runs the first three automatically on this PR and must pass):

- [ ] `cargo fmt --check`
- [ ] `cargo clippy --all-targets -- -D warnings`
- [ ] `cargo test`
- [ ] CI check `test` is green (required by the `main-protection` ruleset)
- [ ] Manual TUI check (describe terminal/OS and steps)
- [ ] Live smoke test, if applicable (room created and ended; `live_status` confirmed Offline)

## UI changes

If the TUI layout or copy changed, include before/after snapshots and confirm they were regenerated intentionally with:

```bash
UPDATE_SNAPSHOTS=1 cargo test --test ui_snapshots
```

## Checklist

- [ ] No cookies, session data, stream keys, or `config.toml` are included in the diff, tests, or screenshots.
- [ ] New user-facing copy exists in both `src/i18n/en.json` and `src/i18n/id.json`.
- [ ] Tests cover the new/changed behavior (RED→GREEN locally).
- [ ] Documentation (README/CHANGELOG/etc.) updated if needed.
- [ ] No unsupported TikTok Studio-only form fields (`third_party`, `use_virtual_stream`) were added.
