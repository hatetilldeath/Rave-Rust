# Rave-Rust v0.15.0 — reliable chat admission
This is a separate functional milestone based on v0.14 commit 930c48b, branch v0.15-chat-qol. It retains the existing B desktop structure; the user has not approved a subsequent visual redesign. The installed root START.cmd and Rave-Rust.exe remain exactly v0.14. To test v0.15, run START.cmd in review-v015-staging or extract the new standalone ZIP into another directory and run START.cmd there. No original Rave native account/room integration.

## Defect and correction

Previously the UI could observe worker pending_chat=0 multiple times, accept >8 messages and clear each draft before the worker received them. The worker then silently discarded the excess. The mixed channel and reconnect drain both had drop paths. The corrected chat has one bounded outbox (8 accepted texts; worst-case 5760 UTF-8 message bytes), with atomic check + stable tag + ownership under a short Mutex. Network I/O does not hold the Mutex. Playback Set/Bye uses the existing generation-fenced channel, no new worker/channel/dependency.

Each accepted message remains in the outbox until its exact current-epoch ACK or explicit terminal uncertainty. Duplicate, unknown, stale, premature ACK releases no capacity. Transient reconnect with the same authenticated seat reuses the tag; changed seat/terminal failure is not replayed. Unknown delivery is not reported as success. The UI retains refused draft including original whitespace, remains editable when disconnected/full, disables Send at full capacity and displays local pending/error count separate from room role. Terminal unconfirmed messages can be explicitly copied with "possibly delivered"/"not sent" labels; no automatic resend and no clipboard change unless explicitly requested. Explicit Leave/exit ends in-memory session; no persisted private chat or guarantee across server loss.

Pacing: up to 8 Say attempts in rolling 1050ms including resend/ambiguous attempts, plus 28 non-Poll commands per stream in 1050ms (Set/Say/Bye), leaves headroom for own server 40 req/s and existing 110ms poll. Existing control loop and due polling precede chat attempts, no added sleep, perpetual timer or thread. Receiver timing under arbitrary network stalls cannot be strictly guaranteed; same-seat reconnection retains outbox. No wire v5/server protocol or Syncer changes.

## Exact tested artifact

- Recovered interrupted build: stage and target/release EXE identical; root v0.14 hash verified unchanged. MSVC C++17 and Rust release compile succeeded.
- Rust fmt check, Clippy --release --offline --all-targets -D warnings normal and sync-bench: PASS.
- 32/32 unit, including 7 independent pure outbox tests (concurrent 32 producers capped at 8, 9th before worker, exact ACK, reconnect, lost/unknown terminal text, rate with fast ACK, no tag overflow) and server-room test that deliberately discards first ACK then replays old tag/stable seat: exactly one original line plus second queued message; all previous 24 unit passed.
- START.cmd --chat-smoke four independent runs PASS. Each real own loopback TLS room: 20 distinct accepted messages observed exactly once in chat snapshots and count drained, four rejected burst drafts never delivered, no initial rate-limit disconnect, host playback remains responsive, same participant ID after guest reconnect. Across these repeat runs 80 accepted observed once and 16 rejected never sent; not a universal exactly-once promise. The deterministic server lost-ACK test covers the stronger deliberate lost ACK case. Mock native GUI tests full/invalid/disconnected preserve exact draft, released capacity re-enables Send, accepted clears only on Ok, terminal recovery preserves original text and ambiguity, no real clipboard access (fake explicit callback).
- Previous actual START.cmd --ui-smoke with own silent test video: PASS including 6 rapid committed host revisions, exact seek inputs, member/chat, fit, fullscreen, own/external routing using fake handoff. 10 backend lifecycle cycles PASS (max listener rebind 31ms).
- Real direct TLS / 40ms each direction + jitter + guest disconnect / local HTTP silent test: all PASS, stable ID, generation 2, chat, video hash/token/pin negatives. Legacy filtered guest clock p95 334 / 335 / 305ms (52 / 42 / 51 samples), RTT max 0 / 103 / 0ms, observed revision mask 111111. Single short run, no sync SLA or improvement claim. v0.12 benchmark is retained as historical. No external endpoint, real credentials, third-party media, WAN/second PC or actual Windows clipboard verification of the new recovery action.

## Resources
Same hidden no-room warm-up/8 samples on ThinkPad, actual idle test with v0.14 root and v0.15 staged. This is not measured visible playback or original Rave feature parity.
| Metric | v0.14 | v0.15 |
|---|---:|---:|
| Private working set MiB | 1.9688 | 1.9727 |
| Private commit MiB | 2.5703 | 2.5742 |
| Resident WS MiB (includes shared) | 14.9219 | 14.9414 |
| Sample CPU % one core | 0.123 | 0.000 |
| Process threads / handles | 5 / 218 | 5 / 218 |
| TCP / UDP sockets | 0 / 0 | 0 / 0 |

Private WS/commit each +4 KiB in paired run; no new idle threads or sockets. Playback E2E active median memory (total WS includes shared pages, startup/transition included):
- direct: host 69.80 / 86.71, guest 69.54 / 86.98, server 12.32 / 2.34 MiB (total WS / private commit).
- delay: host 69.85 / 87.10, guest 69.61 / 87.00, server 12.32 / 2.32 MiB (total WS / private commit).
- url: host 75.98 / 89.07, guest 76.60 / 88.82, server 12.33 / 2.34 MiB (total WS / private commit).

EXE 2,265,088 bytes, SHA-256 49e7919c08da9b9c9d1c438f0a8171c1ecf109c253d268a52257b09b52c1d8a7. Root v0.14 SHA-256 07585d5b3b410c404f3250688b22a36f3f4801a43b9460a4911995116a0470b2 remains installed. GitHub remote count 0; gh.exe unavailable; Git Credential Manager recognized but GitHub account list not verified, no credentials inspected, repository creation or push performed.
