# Rave-Rust v0.12.0 — real rapid controls and reconnect

Base stable release: v0.11.1, commit 631f34d; preserved old ZIP and EXE. This is an independent Rave-Rust own-room milestone, not native login/join to original Rave. Wire v5, TLS pinning, room identity, media adapter and visual layout are unchanged.

## Changes

- Host input is projected from a fresh authoritative snapshot plus the last accepted queue intent. Rapid toggle and repeated ±10-second native controls no longer reuse stale decoder state. A queued intent predicts an expected revision floor, **not a server ACK**; failed queues do not change it, stale/role/generation changes invalidate it, and playback commands are never replayed after reconnect.
- The synchronizer distinguishes observed, issued correction and actually converged epochs. A superseded physical seek is serialized until Media Foundation stops seeking, does not train adaptive seek lead, and cannot consume the new epoch's first correction privilege simply through snapshot arrival. Same-epoch timeout release is not a training observation; EOS-clipped aim is not learned.
- After losing a healthy connection with a recent snapshot the first retry can be 120ms, at most once per 3 seconds; subsequent unsuccessful retries use bounded exponential backoff (250 to 2200ms). No playback controls before a fresh snapshot.
- No new idle runtime worker/dependency or external service. Added opt-in real rapid benchmark, strict-mode long recheck and sustained loopback refusal test.

## Repeated rapid benchmark, real server commits

Baseline feature build used 631f34d with measurement-only instrumentation. The measured candidate has the behavior above, before the release version-string bump. Same silent 640x360 30fps numbered H.264 fixture, SHA-256 `89b6dd3fbbc99a25d5e342db1125fa5a9c86d477f69567fcb55be9c9ba1df88b`. Nine trials/version (3 direct, 3 delay/drop, 3 loopback HTTP Range); 19 fixed absolute controls in three bursts (280–340ms cadence), 171 verified ordered server commits/version, real host and guest decoders. Separate short forced drop between bursts. Server QPC commit reference immediately after Timeline::set, 1ms quantization; retain **every** sampled clock/mode/seek row, including obsolete states. Latest burst settle requires correct fresh connected revision/epoch, playing/paused mode, not seeking, error ≤150ms held ≥400ms with ≤150ms sample gaps. Intermediate revisions may be superseded, no false hold requirement. No presented-frame timing or WAN/two-device benchmark.

All baseline and candidate trial gates **9/9 PASS**, no harness failures. Fixed comparative guard PASS: all absolute gates, no >10% per-scenario/role raw transition p95 increase, guest latest-burst median not worse by >100ms, guest reconnect median improved.

Guest metrics (ms; baseline → candidate):

| Scenario | Steady p95 | Raw transition p95 | Raw reconnect p95 | Fresh viewer snapshot after drop (median) |
|---|---:|---:|---:|---:|
| Direct | 52 → 45 | 5424 → 5309 | 204 → 170 | 350 → 190 |
| Delay/drop | 46 → 47 | 7459 → 7499 | 464 → 356 | 669 → 510 |
| HTTP Range | 48 → 44 | 5391 → 5396 | 192 → 159 | 352 → 191 |

Aggregate guest held reconnect settle median **722 → 564ms**; first fresh state arrives sooner in all nine paired scenario runs. Direct actual settle [430,1159,1146] → [209,243,969]; delay [713,748,722] → [564,617,662]; HTTP [1122,415,352] → [267,614,237].

Caveat: raw rapid-transition error includes deliberate multi-second position jumps and is not a normal viewing SLA. Guest held latest-burst median **179 → 220ms**, a +41ms regression, still below the declared guard. Per-scenario guest burst medians 94/297/92 → 142/325/101ms. Guest stale pending transition samples 11/9/16 → 15/12/16; these include physical seek still in progress and samples between Syncer ticks. No claim that stale-pending frequency or every decoder seek improved. Actual rapid input correctness is separately tested through native buttons.

## Sustained local refusal stress (single case per version, not aggregate)

A separate real opaque TLS loopback gate closed the guest TCP socket and refused subsequent connections for 3599/3600ms. The host committed all seven final-burst controls while the guest was unavailable. In both versions the guest stayed paused after the 250ms grace, no connected fresh snapshot appeared during refusal, stable participant identity/role and final revision 19 were verified. First fresh latest state and strict held settle after restore: baseline 331ms, candidate 395ms (single-case +64ms, not an improvement). Refused attempts 3/4. Backoff scheduling relative to restoration varies; this is not a long outage SLA.

## Original long regression, stricter actual-state recheck

Same previous 9-trial long methodology, clock-only original gate **PASS**, steady p95 direct/delay/HTTP **44/45/44ms** (saved v0.11 baseline candidate 43/46/44). New stricter qualifier also checks connected, !seeking, correct actual and authoritative play mode, fresh (≤500ms) accepted state. Reanalyzing the saved v0.11 raw under the same stricter qualifier and comparing v0.12 gives 45/45 event gates in both:

| Strict long event | v0.11 p95 settle | v0.12 p95 settle |
|---|---:|---:|
| Play | 343ms | 203ms |
| Seek | 387ms | 361ms |
| Pause | 586ms | 565ms |
| Resume | 869ms | 445ms |
| Reconnect | 825ms | 673ms |

Clock steady has no major regression. Physical display-pair timing remains unverified; these are actual decoder clocks, revision and play/seek state in own loopback rooms. No official Rave link, account, API, remote server or protected music used.


## Production release validation

- Offline `build.cmd` v0.12.0 **24/24 Rust unit tests** (three new HostControls tests: rapid toggle/relative seek, generation/failed-queue behavior, EOS and stale snapshot). Format and strict Clippy default + opt-in feature, all-targets, passed. Five separate Python analyzer tests passed.
- Actual `START.cmd --ui-smoke`: native double-toggle + repeated forward/back controls verify **six committed revisions**, then existing Join/explicit fake system handoff, native search/create/chat/volume/aspect/fullscreen/play/leave checks passed. No actual invitation link opened.
- `START.cmd --backend-smoke`: 10 create/join/leave cycles, max listener rebind wait 46ms.
- Local file, delay/drop and loopback HTTP Range `smoke.ps1`: 3/3 PASS; token, media and certificate mismatch rejected, stable ID and reconnect, observed revision masks 111111, chat delivered/ACK. Legacy short filtered p95 358/350/335ms (one short run each; variability, not a gate or frame SLA). In particular HTTP legacy filtered estimate was higher than the prior v0.11.1 single run; the repeatable long and rapid profile results are reported separately.
- Own-window visual review 1120x650 and 730x520 passed and visually inspected (playing/paused, fitted video, real own TLS room/chat). No UI redesign.
- Production EXE 2,188,288 bytes (+4,608 relative to v0.11.1), SHA-256 `24a757a1cff6d5f4a2c9719e487a0610345469abe30b5061f762548446414d88`. Previous v0.11.1 release ZIP SHA-256 unchanged `88cc32331b3a0b694813b81c0c56711b10aaa003964c91684e777c42789b2fcf`.

## Paired idle resource check

Two ordinary no-argument releases with the same own lobby assets, identical hidden-window launch helper, no room/playback, eight samples after 8s warm-up; one run each on the same PC. Not a claim about visible playback RAM or entire feature parity.

| Metric | v0.11.1 old | v0.12.0 |
|---|---:|---:|
| Private working set, MiB | 1.996 | 1.965 |
| Private commit, MiB | 2.598 | 2.562 |
| Working set (incl. shared), MiB | 15.777 | 14.926 |
| Threads | 5 | 5 |
| Handles | 224 | 218 |
| TCP/UDP endpoints | 0/0 | 0/0 |
| Measured CPU % one logical core | 0.123 | 0.000 rounded |

No observed idle resource regression in this paired run; variation is not evidence of guaranteed memory reduction. Hidden launch may affect working-set residency; visible-window correctness was verified separately. CPU zero is a rounded/quantized sample, not literally zero. GPU and whole-system memory not measured.

## Reproduction / remaining scope

Launch `START.cmd`. Old 631f34d and v0.11.1 archive remain preserved. Opt-in test executables in evidence are not the production app; baseline instrumentation and raw captures permit independent evaluation. Do not interpret temporary loopback invite IDs, user-supplied link candidates, or measured own-room clocks as native compatibility with Rave. No official room or account opened. No GitHub push (no verified authorization). Next: compare real second-device LAN with actual displayed frame timing and improve burst coalescing/seek landing without sacrificing latest-state semantics. A direct native Rave backend still requires an authorized supported integration contract.

