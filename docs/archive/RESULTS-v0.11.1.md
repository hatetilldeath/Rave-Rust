# Rave-Rust v0.11.1 — verified invitation-domain fix

Base: v0.11.0 (14a5cf7), preserved previous ZIP. Change limited to external-link classification, form text and tests. Own-room TLS protocol, decoder, clock/revision logic, synchronization and permissions are unchanged.

## Reproduced acceptance issue
The original official desktop application presents rave.link invitations. v0.11.0 rejected that HTTPS host before reaching the explicit system-handoff action.

Public first-party association metadata verified 2026-12-24 UTC, HTTPS 200 JSON with redirects disabled:
- [rave.link Android App Links](https://rave.link/.well-known/assetlinks.json) and [rave.watch Android App Links](https://rave.watch/.well-known/assetlinks.json): exact com.wemesh.android package and URL delegation. Published certificate sets overlap on one exact fingerprint (2 and 1 respectively).
- [rave.link Apple Universal Links](https://rave.link/.well-known/apple-app-site-association) and [rave.watch Apple Universal Links](https://rave.watch/.well-known/apple-app-site-association): 3 and 2 associated app identifiers, one exact identifier shared. rave.link publishes no explicit path exclusion; rave.watch publicly excludes service paths.

No actual invitation path was opened, copied, resolved or tested. The change does not validate that a candidate corresponds to a live room or enable native login/join.

## What changed
- Accept only exact canonical HTTPS prefixes and hosts rave.link and rave.watch, preserving the input unchanged. Reject credentials, explicit ports, ambiguous/foreign hosts, raw/encoded forbidden characters, invalid percent escapes, URL root path, noncanonical spellings and recognized service paths on both domains. No prefetch or requests.
- Join form presents both supported external domains and only the explicit “Открыть ссылку Rave” action for a candidate; no media/name fields. Actual system handler may open Rave separately or a browser.
- Unit negatives, fake opener, local backend rejection and real GUI smoke now cover both hosts. The production opener remains unchanged.

## Verified release
- Offline build.cmd: 21/21 Rust tests. fmt and strict Clippy (all targets, default and opt-in sync-bench) PASS using installed Rust 1.99.1.
- START.cmd --ui-smoke: real event routing for both domains, fake opener called exactly once with unmodified URL after explicit button event, suffix-host and service path negatives never reach opener, no room/media created. Own-room controls still PASS.
- START.cmd --backend-smoke: 10 create/join/leave cycles, max listener rebind 31 ms.
- Three loopback functional E2E scenarios (file, delay/drop, HTTP Range test media): all PASS, rejected wrong file/token/certificate; observed revision masks 111111, chat, stable identity and reconnect.
- Legacy short filtered clock estimates p95 359 / 369 / 108 ms, not a repeat of v0.11's long phased benchmark or a physical frame SLA.
- Actual own-window reviews 1120x650 and 730x520 PASS; checked real synthetic rave.link Join screen and empty-state copy visually at both sizes. Other captures include own TLS room/paused player. No real original room was opened. Review harness requires output directory to exist.
- Release executable: 2,183,680 bytes (2,048 bytes below v0.11.0), SHA-256 bf37cb0c1e271ef5867741322f9408394ec8f3d543880c4397e67c69ebeba451. No new idle/runtime dependencies; patch RAM and long sync gate not separately rebenchmarked.

Native connection to original Rave is not included. Launch START.cmd. The public metadata checks above support only the controlled system-handoff domain allowlist; official room protocol remains unverified.

