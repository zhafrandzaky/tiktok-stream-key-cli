# Security Policy

## Supported Versions

| Version | Supported |
| ------- | --------- |
| 0.1.x   | Yes       |

## Reporting a Vulnerability

Please **do not** report security vulnerabilities through public GitHub issues.

Report them privately using [GitHub Security Advisories](https://github.com/zhafrandzaky/tiktok-stream-key-cli/security/advisories/new) for this repository. Include:

- A clear description of the issue and its impact.
- Steps to reproduce or a proof of concept.
- Affected version/commit and operating system.
- Any suggested mitigation, if you have one.

Reports are handled on a best-effort basis; there is no formal SLA. Please allow time for investigation and a fix before any public disclosure.

## Sensitive Data

This tool reads TikTok session cookies from local browser profiles and displays RTMP stream keys. Treat both as secrets:

- **Never** paste cookies, `sessionid` values, storage-state files, stream keys, or full `config.toml` contents into a public issue, discussion, or pull request.
- Redact room IDs, server URLs, and account handles if they are not necessary to reproduce the problem.
- When sharing logs or screenshots, remove any credential or cookie data first.
- The project does not store cookies on disk; `config.toml` contains only language, theme, and the last source id.

If you believe a credential was exposed (for example, committed by accident), revoke/rotate it immediately (end the LIVE room and log out of the affected TikTok session) and report the exposure privately.

## Scope

In scope: bugs in this repository's code that could leak cookies/stream keys, bypass the in-memory-only cookie handling, execute untrusted input, or cause unintended LIVE room actions.

Out of scope: vulnerabilities in TikTok's services, browser cookie-store security, or third-party dependencies (report those upstream), and issues requiring a compromised local machine or browser profile.
