# Rave-Rust v0.11.0 — measured own-room synchronization

## Что реально изменилось
В отдельной копии baseline v0.10 (`e3650c5`) добавлена только test-only QPC-инструментализация. SHA-256 исходного блока Syncer `27cee0a7a64fe6387315db77bcb23a78b964e6c496b96b3a6293254ef07a8dbd`. В двух direct baseline trials и по одному delay/HTTP наблюдали decoder reset: после успешного SetPlaybackRate, GetPlaybackRate вернулся к 1.0, тогда как cache Syncer оставался изменённым; 364/2271 steady samples с расхождением actual/cache >0.015. Guest target и host-observed target различались p95 лишь 1–2 ms, поэтому основной найденный bottleneck был playback/seek, не TCP/TLS. В candidate:
- Actual `IMFMediaEngine::GetPlaybackRate` читается при коррекции повторно (приём запроса не гарантирует сохранение скорости после Play/Seek). Повтор bounded, deadband 45ms, ±6%, cooldown 300ms. Не повышаем скорость бесконтрольно.
- Seek lead отдельно для уже играющего и стартующего двигателя; initial 120/180ms, обучение после подтверждённого completed seek той же revision/generation, поправка ≤65ms за измерение, диапазон 35–280ms. Пауза и потеря authoritative snapshot не продолжают stale playback; revision/generation проверяются отдельно. Repeated hard seek cooldown 650ms, не корректировать при незавершённом seek.
- Client `RevisionFence` отвергает stale q/revision внутри authenticated generation, позволяет equal revision с новым poll; новое подключение создаёт новый fence. Wire v5, TLS pin, roles, own-room protocol без изменений. Старый `smoke.ps1` уточнён: exact-once chat + guest ACK, выводит `observed_revision_mask`; краткие disconnect/updates допускают coalescing, не обещаем наблюдение всех промежуточных ревизий там, где проверка этого не требует.
- Прошедший измерения Syncer перенесён byte-for-byte по его отформатированному блоку, SHA-256 `813c9a21e0635c7ead3e5719869adbd573d5b823287543765f9a3e79a82df3db`; `gui.rs` и `client.rs` идентичны прошедшей candidate копии. Обычный EXE не имеет нового benchmark CLI/module (feature `sync-bench` выключена), не запускает дополнительный process/runtime/worker. UI v0.10 сохранён.

## Методика real clocks — одинаковая до / после
Один Windows ПК, два отдельных Media Foundation clients и сервер. Собственный беззвучный 30s/900-frame 640×360 30fps numbered H.264 fixture; SHA-256 `89b6dd3fbbc99a25d5e342db1125fa5a9c86d477f69567fcb55be9c9ba1df88b`. Проверка Python analyzer 5/5 unit, decoder 900/900 sequential IDs, без audio stream. До и после по 3 попытки каждого сценария (9+9), каждая ~28s. QPC общая шкала на одной машине, raw sample ∼62ms; `reference_ms` prior host-observed authoritative room target интерполирован до guest timestamp в пределах 150ms. Raw также сохраняет guest target, host/player clock, seeking, actual rate, generation/revision, RTT. Реальные enqueue/forced-drop timestamps. Fixed windows play/seek/pause/resume 2300ms, reconnect 3000ms, steady вне их; никаких вычёркиваний sample из-за seek/коррекции. Неизвестные данные не заменяются нулями. При convergence новая revision должна быть наблюдена с обеих сторон, reconnect также должен подтвердить новую generation. Strict proposed gate steady p95 ≤150ms на каждой попытке и сценарии; переход ≤1500ms, reconnect ≤2500ms, удержание ≤150ms 400ms. `run_bench.py` различает functional и analyzer result.

В обоих наборах все 9 sessions подтвердили **все 5 revisions (0–4), stable role/ID, exact single chat + ACK, media frame-counter activity, reconnect**. Baseline 4037, candidate 4053 raw rows; steady 2271 и 2284. Ни одной steady sample без clock; отдельный startup/transition/reconnect остались в CSV.

| Сценарий | Baseline steady p95 (3 x trial), ms | Candidate steady p95 (3 x trial), ms | Aggregate p95 до → после | Max steady после | n до → после |
|---|---|---|---:|---:|---:|
| Direct | 169 / 171 / 109 | 41 / 40 / 44 | 170 → 43 | 46 | 756 → 761 |
| Delay 40ms + jitter 0–20ms per direction + TCP drop | 88 / 171 / 108 | 41 / 46 / 51 | 170 → 46 | 62 | 757 → 762 |
| Loopback HTTP Range | 92 / 79 / 171 | 44 / 60 / 44 | 171 → 44 | 82 | 758 → 761 |

**Baseline analyzer FAIL; candidate PASS (все 9 individual и 3 aggregate clock gates).** Снижение aggregate p95 ошибки относительно authoritative target ≈73–75% в этих конкретных собственных сценариях. Не равно скорости приложения или гарантированному физическому sync. Steady `seeking_samples=0`, `hard_seek_resets=0` в обоих наборах: улучшение не достигается непрерывной перемоткой. Candidate actual non-unit rate samples: 2 / 49 / 26, контроллер возвращается к unity при малом error.

### Actual player clock ↔ player clock (secondary measurement)
Приорный host media clock спарен с guest по QPC в пределах 150ms; интерполяция на elapsed по наблюдаемому playback rate (не применяем при seek или смене revision); все steady pairs доступны, p95 возраста host sample ≤48ms. Не путать с гостевым clock vs server target. Не является измерением показанных физических кадров.

| Сценарий | p95 drift host↔guest baseline | p95 candidate | Max candidate |
|---|---:|---:|---:|
| Direct | 95ms | 79ms | 80ms |
| Delay/drop | 124ms | 81ms | 97ms |
| HTTP Range | 97ms | 81ms | 83ms |

### Переходы и reconnect
Unfiltered raw host target error p95 во время переходов (включая реальный скачок цели и время незавершённой команды): direct 170→88ms, delay 170→122ms, HTTP 170→112ms. Reconnect raw p95: direct 230→176ms, delay 576→491ms, HTTP 244→168ms. 491ms — реальная оставшаяся временная ошибка при полном TCP drop, не steady p95; нужно отдельно улучшать recover.

| Event | Baseline gate passed/9 | Candidate passed/9 | Baseline p95 time-to-converge среди успешных | Candidate p95 time-to-converge |
|---|---:|---:|---:|---:|
| Play | 9 | 9 | 202ms | 281ms |
| Seek | 9 | 9 | 203ms | 264ms |
| Pause | 9 | 9 | 267ms | 250ms |
| Resume | 5 | 9 | 125ms (4 не сошлись) | 869ms |
| Reconnect | 9 | 9 | 728ms | 758ms |

Итого 41/45 → 45/45 gates. Некоторые переходы медленнее в этом прогоне, зато resume больше не зависает вне окна; улучшение steady не означает, что каждый отдельный event ускорен. Сильная цель следующего этапа — rapid controls и reconnect recovery, в т.ч. более короткие события/forced outage, повторы и clock-epoch/seek-settled state. Не расширяем wire без доказанной нужды.

## Software presented frames — отдельный диагностический эксперимент
1. Видимые собственные host/guest окна, PrintWindow root HWND + PNG, exact fitted crop: обе полосы с реальными frame IDs декодированы на всех 21/21 кадрах каждого устройства-процесса. Median capture intervals 115 / 123ms. Strict pairing worst-case ≤16.7ms: **0**. Exploratory 21 midpoint-only пары p95 100ms; неприемлемо считать строгим frame SLA.
2. Fast DIB readback, `PrintWindow(video HWND)` directly, no PNG encoding, no desktop DC, GDI flush внутри измеренного периода. 12/12 валидных на каждом плеере, method=1 child в каждом, начала capture совпали по QPC. Но PrintWindow всё ещё блокировал медиану 87 / 95.5ms, strict pairs **0**, ограничитель остановил дорогой sampling после 12. Midpoint-only p95 100ms, только exploratory (до 3 frame periods при 30fps). Это доказательство actual decoded frame presence, не доказательство того, что кадры физически появлялись синхронно. Обе отдельные visible run не включались в clock gate, имели всего 1 trial и gaps из-за захвата. Для строгого сравнения нужна более точная общая capture/physical-display методика на двух разрешённых устройствах.

## Production release functional regression
MSVC/rustc 1.99.1 offline: `build.cmd`, 21/21 unit, fmt и strict Clippy default + `--features sync-bench`. Release EXE 2 185 728 B (+1 024 B к v0.10), SHA-256 `7b20d279ad33836fa79184c684982163317646f3a0f2363db41aef94f9358c1d`. `START.cmd --ui-smoke test-pattern.mp4`, backend 10 cycles (max rebind 31ms), 1120×650 actual-window review (playing, pause, toggle chat, TLS guest, focus and aspect), три обычных E2E с коротким 12s silent fixture PASS (play/seek/pause, stable ID, exact chat+ACK, incorrect token/media/cert rejected), observed masks 111111. В короткой legacy filtered smoke sequence p95 352 / 134 / 258ms (52/60/54 samples) в этих runs, не формальный gate и не claims о стабильном rapid playback. Direct был хуже одного старого прогона, это оставшийся сценарий, который требует отдельного raw phased benchmark. Не подменять эти значения успешным long fixture gate.

| Short functional E2E | Host/Guest WS MiB | Host/Guest private commit MiB | Server WS MiB |
|---|---:|---:|---:|
| Local file | 67,84 / 67,86 | 87,23 / 87,14 | 12,30 |
| Delay/drop | 68,38 / 67,96 | 87,07 / 87,64 | 12,30 |
| Loopback HTTP Range | 75,32 / 75,13 | 89,16 / 88,96 | 12,31 |

WS включает shared pages, не уникальная RAM; GPU/system memory не измерены.

## Idle A/B ordinary START.cmd, same laptop
8s прогрев, 8 samples системных Windows Perf counters, пустое видимое lobby. CPU = процессорное время процесса / wall time в % одного logical core, 22,52 / 19,57 sec.

| Metric | v0.10 old ZIP | v0.11 release |
|---|---:|---:|
| Private working set MiB | 3,137 | 2,703 |
| Private commit MiB | 4,094 | 3,555 |
| Combined WS MiB | 22,902 | 19,484 |
| Threads | 5 | 5 |
| Handles | 259 | 229 |
| TCP/UDP | 0 | 0 |
| CPU % one logical core | 0,000 rounded | 0,082 |

No new idle process/thread/socket. Old v0.10 measured 2,711 MiB during a previous pair, so this variation is not evidence of a guaranteed memory reduction. v0.11 idle private WS ~2,7MiB in this run.

## Не реализовано и следующий шаг
Все тесты loopback одного ПК, не настоящий WAN/LAN нескольких машин, не физический playback SLA, не длинный soak, не reverse подключение к оригинальному Rave. Не менялись firewall, original Rave, user accounts, official APIs, не открывался чужой protected content. Native compatibility с Rave требует отдельно подтверждённого документированного/авторизованного контракта. Обновление не меняет свою внешнюю handoff политику. Следующий измеримый этап: rapid play/pause/seek+reconnect с неотфильтрованными фазами и несколько repeat trials; отдельно измерение actual present двух физически разрешённых клиентов. AuthProvider/RoomBackend v2/MediaClock и join-before-media могут рассматриваться при наличии проверенного интерфейса, не части этой версии. GitHub не push: нет подтверждённой авторизации. Стабильная v0.10 и предыдущие ZIP сохранены.
