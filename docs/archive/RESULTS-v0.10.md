# Rave-Rust v0.10.0 — polished native UI, route guard and playback rate readback

## Сборка и поведение
- MSVC / rustc 1.99.1, `build.cmd` offline, 19/19 unit-tests (включая новый отказ публично известных service/auth paths); `cargo fmt --all -- --check`, `cargo +1.99.1 clippy --all-targets --release --offline -- -D warnings` успешны. EXE 2 184 704 байта, SHA-256 `fd794a142194111a9dc7ccfe82c82e7cf66ab3f5f01cdfec850b674ed1415823`. +20 992 байта против v0.9.
- `START.cmd --ui-smoke test-pattern.mp4` после последней сборки: локальный поиск/clear/recent/drop, create/join-first/invalid/official fake opener, LAN chooser без bind, TLS участник, play, seek preview, local volume, pause/fullscreen/leave, длинный чат/anchor, clipboard failure, тест последовательности видимых Tab целей в create/join; readback принятого `IMFMediaEngine::SetPlaybackRate(1.0)` совпал с 1.0. Тест Tab проверяет общую функцию выбора следующего native HWND, не полный физический ввод/скринридер.
- `--backend-smoke`: 10 create/join/leave, max listener rebind wait 32 ms, права ведущего/гостя. Wire v5 не менялся. Внешние сервисные paths `/_/…`, `/__/auth/action/`, `/__/auth/handler/`, `/.well-known/` и их escaped variant не вызывают opener. Несистемный exact-host HTTPS URL остаётся кандидатом на ручной OS handoff, не доказанным приглашением. Тесты не обращаются к оригинальному backend или аккаунту.
- `START.cmd --review`: финальные собственные окна 1120×650 и 730×520, по 12 PNG, real TLS guest + delivered chat + немой локальный ролик, pause, chat hidden, три Join состояния, Create. Визуально проверены lobby, room, forms; исправлено пересечение внешнего кольца focus с native EDIT и повторно отрисовано. High-contrast semantic branch форсирован только в тестовом окне с текущими Windows system colors; ОС не переключалась. Native tooltip в коде создаётся lazily, интерактивный dwell физической мышью не подтверждался отдельно.

## Polish и геометрия
- Свой compact UI: subdued warm/cobalt background, inset search с совпадающей заливкой EDIT, media card с inset thumbnail и двумя stop-ами тёмного gradient, лёгкий source rail. Оpaque чат, локальный tint transport tray, плоские tabs, pill скрытия и отдельный Composer. Rounded outer focus rings по форме controls, dark focus на светлых; при HC — system colors вместо фиксированных gradients. Реальные данные, не фиктивный public feed. Motion только локальные controls.
- Fitted 1280×720: 772×434 (viewport 772×512) при 1120×650 и 444×249 (viewport 444×382) при 730×520. Скрытый чат: 910×512 и 679×382. Fullscreen 1432×806 (1535×806 viewport). Aspect корректен с учетом округления целых пикселей. Native player продолжает использовать Media Foundation. Снимки — PrintWindow собственного HWND, не кадры других приложений.
- Средняя абсолютная разность RGB в crop media card относительно idle: 1120×650 intermediate 11,388, settled 14,283; 730×520 intermediate 11,202, settled 14,050. Reduced motion совпадает с settled по пикселям crop (0,000). Таймер завершен, тест WM_SIZE(SIZE_MINIMIZED) и test-only contrast подтверждают motion stop; WM_ACTIVATEAPP false/скрытие закрывают подсказки. Настройки Windows не изменялись.
- 96 DPI (GetDpiForWindow); 125/150% DPI, физическое High Contrast theme and screen reader не проверены. Не заявляем pixel-perfect совпадение с оригинальным Rave.

## Own-room E2E
Три локальных сценария после final build: server, host, guest в отдельных процессах; реальное H.264, TLS и content SHA-256, 6/6 состояний, игра/перемотка/пауза, chat ACK, reconnect с generation=2 и тем же ID. Во всех сценариях отвергнуты неверный token, другое видео и другой TLS сертификат.

| Сценарий | Host / Guest working set, МиБ | Сервер WS, МиБ | Host / Guest private commit, МиБ | p95 clocks guest/target |
|---|---:|---:|---:|---:|
| Direct local file | 67,39 / 68,24 | 12,25 | 86,00 / 86,98 | 49 мс / 49 отсчётов |
| Delay+TCP drop, RTT max 117ms | 68,85 / 69,11 | 12,23 | 86,11 / 87,39 | 284 мс / 27 отсчётов |
| Loopback HTTP Range | 76,49 / 76,46 | 12,27 | 89,18 / 88,71 | 296 мс / 26 отсчётов |

WS включает shared pages, GPU/system memory не измерена. Изменение Syncer: не хранить ложный результат rejected playback rate; запрос проверяет HRESULT и считывает реальную установленную скорость через GetPlaybackRate, сохраняет debounce. Не меняет сетевой протокол или tolerances. Этот единичный direct прогон не доказывает общее улучшение p95, задержка/HTTP не уложились в 150 мс. Сохраняем честный status `SLA not established`. Нужен следующий этап с measured real-frame/phase benchmark и повторными независимыми trial; подготовлен отдельный SyncBench utility, не включается в клиент и не является реальным замером двух экранов.

## Idle A/B: v0.9 → v0.10
Один Windows ноутбук, предыдущий ZIP и новый EXE, обычный START.cmd, 8 сек прогрева, 8 samples из Windows Perf counters, пустое видимое лобби, без комнаты/воспроизведения; свободная RAM ~4,3 ГиБ. CPU = суммарное процессорное время процесса / wall time в процентах одного логического ядра (26,24 / 21,22 с).

| Метрика | v0.9 | v0.10 |
|---|---:|---:|
| Private WS, МиБ | 2,785 | 2,711 |
| Private commit, МиБ | 3,672 | 3,527 |
| WS incl. shared, МиБ | 20,188 | 19,270 |
| Threads | 5 | 5 |
| Handles | 235 | 229 |
| TCP/UDP sockets | 0 | 0 |
| CPU %, one logical core | 0,064 | 0,229 |

Private WS −0,074 МиБ в этом коротком A/B; не обещаем постоянное снижение памяти. CPU +0,165 процентных пункта одного ядра, не 0,229% всей машины. Никаких дополнительных процессов/потоков/сетевых сессий, без постоянного blur/WebView/Chromium. CPU зависит от событий окна и фона. Реальный функционально эквивалентный тест с оригинальным Rave не проводился.

## Границы
Собственные комнаты работают; cross-PC/WAN, публичный сервер, оригинальные серверы/аккаунты Rave, YouTube/Netflix и голос пока не реализованы/не проверены. Оригинальное Rave не изменялось; не открывались приватные endpoint, аккаунты или защищённое видео. Ручной handoff не присоединяется в нашем клиенте и не доказывает тип оригинальной комнаты. Предыдущий commit e5a41ae и v0.9 ZIP сохранены. Настройки Windows, firewall и DPI не менялись. GitHub push не выполнялся: авторизация не подтверждена.
