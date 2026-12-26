# Rave-Rust v0.13.0 — native visual and interaction polish

Base: verified v0.12 commit `bf49579` and preserved v0.12 ZIP. Independent Rave-Rust rooms; not an authorized native client for original Rave. Visual direction from five independent design reviews and Impeccable Operate, then one integration and actual window captures.

## Real changes
- Lobby: warm/cobalt native atmosphere, clearer compact source shelf and create CTA, original cohesive path glyphs, drag/drop hint, meaningful card affordance. No fake public room feed or streaming integrations.
- Room: source-aware dark colors on static surfaces and outside the fitted video rectangle; 32×18 thumbnail hue sampler, separate upper/lower accents, cache-only worker bounded to one. Own demo art is sampled; direct URL/no eligible local thumbnail uses neutral fallback. No frame extraction/persistent thumbnails/network/blur over video. Native opacity and aspect preserved, reduced motion/high contrast remain.
- Form: shared geometry and readable basename when unfocused; early name validation and disabled fields during loading, Cancel remains enabled. Local mode fallback if LAN unavailable.
- Playback: per-event seek values preserved (previous mutable shared slider could collapse different events); actual white position vs hollow local pending intent, generation-scoped host projection unchanged. No wire or Syncer change.
- Chat: unread across participant view/hidden chat; actual content scrollbar and PageUp/Down/Home/End when tab focused. No chat queue protocol change; atomic queue reservation for extremely rapid messages is a separate known issue, not claimed fixed.

## Acceptance on Windows ThinkPad
- Native MSVC C++17 and release Rust build; fmt check; strict Clippy -D warnings normal and sync-bench; 24/24 unit passed.
- Tested actual START.cmd in isolated identical bundle, no external handoff launch: join-first/invalid/own/fake official opener, search/drop/keyboard tab, early validation/loading freeze, distinct queue targets (275 and 825), participant unread, rapid double toggle and repeated relative seek with six committed revisions, aspect/chat hide/volume/play/mute/fullscreen/leave. PASS.
- 10 backend create/join/leave cycles, max listener rebind 31 ms. PASS.
- Real TLS own-room three-process loopback E2E direct / delay+jitter+disconnect / direct HTTP local test media: all PASS, chat, stable ID, generation 2 reconnect, mismatching media/token/pin rejected. Legacy filtered p95 44 / 341 / 336 ms (54 / 51 / 48 samples), not presented-frame timing or a new sync SLA. Observed revision mask 111111 in these runs. Last release measured more rigorous rapid gate; not repeated here because the Syncer/wire unchanged.
- Real program-generated window captures: 1120×650, 730×520, 1440×884, including create/expanded, three join states, lobby, room, paused/hide chat. Aspect (source 1280×720) fitted 772×434, 444×249, 1069×601 respectively. Hover settled, reduced motion did not animate, window-scoped high contrast branch, minimized animation timer absent. Tested own silent demo and test pattern; no user setting changed. Actual demo-source palette verified visually; alternate user-file cache-hit not proven on live file (designer provided separate synthetic two-hue proof). Keyboard history new code compiled and present; independent real key-navigation and high DPI physical display tests were not performed. No external Rave account, WAN, second physical device, or proprietary media used.

## Resource checks (MiB)
Same laptop, hidden no-room launch, identical silent demo files, 8-second warm-up, eight per-PID Win32 private WS samples in each case.
| | v0.12 | v0.13 |
|---|---:|---:|
| Median private working set | 1.9766 | 1.9805 |
| Median private commit | 2.5703 | 2.5781 |
| Total working set (includes shared pages) | 14.8984 | 14.9375 |
| Threads / handles | 5 / 218 | 5 / 218 |
| TCP / UDP sockets | 0 / 0 | 0 / 0 |
| Sampled idle CPU (% one core, rounded) | 0.0 | 0.0 |

Private WS rises by 4 KiB, private commit by 8 KiB in this paired run; no new always-on worker/process. Hidden idle baseline does not represent actively rendered/video room memory or feature parity with the original Rave. Total WS and private commit of latest short playback runs (host / guest, includes startup/transition samples): direct 78.51 / 78.73 MiB WS, 97.27 / 97.68 MiB private commit; delay 78.86 / 78.48 MiB WS, 97.78 / 98.27 MiB private commit; local HTTP 85.50 / 85.64 MiB WS, 99.94 / 99.70 MiB private commit. Server total WS ~12.3 MiB. There is no assertion of apples-to-apples playback RAM improvement; this is not an active playback private-WS measurement.

EXE: 2,217,984 bytes, SHA-256 `861b86ca0e1128320aade3789f532c8879d628b94f0dccf4dd5337ea6cefbd8b`. Start with START.cmd or Rave-Rust.exe. No browser bundles. GitHub not authorized; local source and archive only.
