# Rave-Rust Sync Bench v1

Независимый бенчмарк для **своих локальных TLS-комнат Rave-Rust**, не адаптер официальных серверов. Не запускает Rave/Rave-Rust, не подключается к backend, не читает профили, приглашения, токены, пути к личным видео и сетевые пакеты. Нужен отдельный CSV-лог из тестовой сессии. Поставляется оригинальное беззвучное видео для проверки физически отображаемых кадров; музыка и чужие материалы отсутствуют.

## Быстрая проверка (Windows)

Распаковать ZIP в отдельный каталог, например `RaveSyncBench`. Работает Python 3.10+ без pip-зависимостей. В Powershell/CMD:

```powershell
py -3 -m unittest -v test_sync_bench.py
py -3 sync_bench.py demo --out synthetic-new.csv
py -3 sync_bench.py analyze synthetic-new.csv --json report-new.json --require-frames
py -3 sync_bench.py demo --bad --out intentionally-bad.csv
py -3 sync_bench.py analyze intentionally-bad.csv --json bad-report.json --require-frames
```

Good ожидает код 0; bad — 2. Некорректный CSV/аргументы — код 1. Скрипт не перезаписывает существующие выходные файлы: укажите новые имена. Синтетические строки не измеряют приложение; включённые demo-good/demo-bad и verify-good/verify-bad — только проверка analyzer.

**Проверено при упаковке:** 5/5 Python unit tests PASS; good PASS с 720 steady samples на сценарий, bad FAIL с кодом 2; полный декодер подтвердил все 900 последовательных frame IDs, 640×360 при 30 FPS, 30.000 с, один H.264 video stream, без аудиодорожки. Реальный Rave-Rust не запускался.

## Видео и кадры

В архиве `sync-frame-fixture-30fps.mp4` — 900 кадров с уникальным шестизначным номером, полосками 4-bit preamble (1010) + 24-bit frame ID вверху и внизу (старший бит первым), и движущейся меткой. Кадр 000000 = 0 ms; кадр 000450 = 15000 ms.

Если ffmpeg/ffprobe уже установлены, можно проверить:

```powershell
py -3 verify_fixture.py sync-frame-fixture-30fps.mp4
py -3 verify_fixture.py --single preview-450.png
py -3 sync_bench.py video --out long-fixture.mp4 --seconds 120 --fps 30
```

`--single` распознаёт полосы в **точно обрезанном видимом видео** (не всё окно, без letterbox/UI). Сравнивает верхнюю и нижнюю полосы; если они не совпали, кадр считать непроверенным, а не подставлять ожидаемый номер. Это полезно для захватов только собственных двух специальных тестовых окон. Декодер проверяет исходный файл, не утверждает, что приложение действительно его показало.

Для physical frame matching запишите host и guest frame IDs по захватам с одной монотонной временной шкалой, с разницей отметок захвата не более 16.7 ms по умолчанию. Желательно одновременные app-only captures или совместная высокочастотная камера, направленная только на два тестовых окна. Не захватывайте посторонние окна или личный контент. Software capture может не доказывать момент фактической засветки пикселя монитора — укажите метод. При 30 FPS разрешение метрики кадров ≈33.3 ms; это не субкадровое измерение.

## Контракт CSV (один sample ≈50 ms)

`capture-header.csv` — готовая шапка. Отдельные trial ID обязательны. В каждом trial время строго возрастает; не догружать строки задним числом и не выбирать только удачные моменты.

| Поля | Значение |
|---|---|
| scenario, trial | direct / delay-drop / http-range; уникальная попытка |
| t_ms | общая монотонная шкала наблюдения, миллисекунды |
| phase | steady, transition или reconnect |
| event_id, event_kind, event_t_ms | пусто в steady; в event window постоянный ID, kind=play/pause/seek/resume/reconnect и timestamp команды |
| reference_ms | авторитетная позиция комнаты **на момент sample**, например `RoomSnapshot.target()` |
| player_ms | guest media clock **на тот же момент**, например `gui::pos()` |
| generation, revision | принятые номера эпохи/ревизии; пусто, пока snapshot нет |
| seeking, rtt_ms | 0/1, наблюдаемый RTT (полезные доп. метрики) |
| rate_requested, rate_actual, rate_ok | желаемая/подтверждённая скорость, 0/1 для результата; пусто при отсутствии значения |
| host_frame, guest_frame, fps, frame_capture_skew_ms | IDs из pixel capture, частота ролика, абсолютная разница timestamps двух захватов |

Первые 9 колонок обязательны. Во время reconnect/transition допускается отсутствие временной шкалы медиа: оставить `reference_ms` или `player_ms` пустым, **не** писать 0 как пропущенную позицию. Пропуск не проходит convergence; пропуск clock в steady вызывает FAIL. Все timestamp одной попытки сопоставимы. На одном ПК можно привязать host/guest события к QPC/Stopwatch с общим абсолютным tick origin, а не к отдельным запускам `Instant::now()`; для разных машин необходима известная общая шкала наблюдения (или общая камера). `frame_capture_skew_ms` обязателен для засчитываемого frame pair. Нельзя выдумывать номера кадров из media clock. Низкий RTT также не доказывает физический sync.

## Интеграция с существующим RoomBackend

В ветке проекта, когда основной агент завершит изменения:

1. В test-only ветви `automation` (main.rs) после получения `RoomBackend.view()` фиксировать одно sample: time, generation/revision, `RoomSnapshot.target()`, `gui::pos()`, `gui::seeking()`, RTT. Брать reference и media clock максимально близко по времени, логировать неопределённость при задержке. Не менять wire v5 для этой инструментализации. Записывать в отдельный ограниченный CSV; не включать имена, URL, токены или путь к файлу.
2. Для переходов сохранять timestamps клика/постановки команды, server accepted revision, first guest snapshot, MF seek-complete; диагностические timestamps допустимы в отдельном trace без закрытых данных. Event window начинать от **host command enqueue** (измерение end-to-end), а не от принятого гостем snapshot. Для reconnect — от test disconnect, не от Welcome. Если clocks независимы, сообщать лишь локальные интервалы до калибровки.
3. Не применять старый smoke-фильтр, который исключал seeking, 600ms после смены revision и 300ms после коррекции. Phase определить заранее по этапам сценария, а не по наблюдаемому значению ошибки. Снимать все точки в заранее заданном steady window; учитывать missing и seeking.
4. Для тестов rate сначала вернуть/проверить HRESULT и фактический GetPlaybackRate; иначе заполнять rate_actual/rate_ok пустыми вместо желаемого значения. `rate_failures` считает отрицательные sample telemetry, а не количество уникальных команд.
5. Отдельно провести видимый тест двух окон на этой же fixture. Собирать кадры по общей шкале (например, ровно обрезанные screenshots) и распознавать frame IDs через `verify_fixture --single`; не брать `FRAMES_RENDERED` вместо ID. Не включайте frame gate до подключения этой методики, но ясно сообщайте отсутствие такой проверки.

### Сценарии

- **Direct:** 3–10 независимых запусков (лучше 10), оба клиента используют одинаковый локальный беззвучный fixture. В каждой попытке play / pause / seek / resume / forced reconnect, 50ms sampling. 30–60 секунд непрерывного steady playback отдельным интервалом (для большей длительности сгенерировать 120s fixture).
- **Delay-drop:** такие же действия, loopback proxy существующего netlab, например 40ms delay + 20ms jitter per direction, forced drop 4000ms; добавьте позже асимметричные профили и длинный soak. Не считать перестановку TLS bytes тестом event ordering.
- **HTTP Range:** тот же fixture через собственный loopback media server. Пауза, перемотка, reconnect, неизменная media identity.
- **Чистые deterministic tests:** повтор/устаревшая ревизия, equal-rev fresh snapshot, generation reset + replay устаревшей команды, gap/missing snapshot, конец ролика, смена источника. Принимаемые revisions/generation в CSV не должны регрессировать. Гипотетический backend должен быть mock, без настоящего сервиса.

После каждой transition/reconnect писать фиксированное окно минимум 2–4s, включая ошибки и период отсутствия state; не останавливать его в момент достижения target и не переносить провальные точки в другое окно. В конце отдельно анализировать стабильность непрерывного воспроизведения.

```powershell
py -3 sync_bench.py analyze own-capture.csv --json own-report.json
py -3 sync_bench.py analyze own-capture-with-captures.csv --json own-frame-report.json --require-frames
```

## Acceptance gates и JSON

Настраиваемые **предложенные** цели собственного проекта, не обещания достигнутой точности:

- steady clock p95 ≤150ms, как aggregated per scenario, так и на каждом trial (nearest rank; без отбрасывания выбросов);
- ≥3 попыток, ≥40 steady samples/попытку, ≥200/сценарий, ≥10s суммарного наблюдаемого steady capture на попытку; разрыв между соседними sample в steady сегменте ≤150ms;
- convergence: первая непрерывная серия sample в пределах ошибки 150ms длительностью 400ms, gaps ≤150ms. Оценивается время начала этой серии от event_t_ms. ≤1500ms обычный переход, ≤2500ms reconnect. Sampling должен стартовать ≤150ms от события;
- required events play,pause,seek,resume,reconnect в каждом trial; для отдельного профиля можно явно изменить `--required-events`;
- optional `--require-frames`: отдельная проверка frame error p95 ≤150ms, valid paired coverage ≥80%, ≥150 пар/сценарий, per-trial проверка и event convergence; учитываются только пары с подтверждённым ID и capture skew ≤16.7ms.
- JSON: schema, source, thresholds, scenarios (clock/frame p50/p95/p99/max, реальные denominators, trial results, coverage, capture gaps, rate/reconnect telemetry), events (event/sample counts and convergence), failures, passed. Нет деления на ноль или тихой подстановки пустых sample. `None`/null означает недостаток данных. Отчёт с clock-only PASS **не доказывает** displayed-frame parity.

Снижать пороги можно только с сохранением методики, а не выбором удобных samples. Если данный benchmark не проходит — выяснить источник через event timestamps / actual speed / seek completion, не скрывать неудачу повышением deadband.

## Если появится разрешённый официальный Rave API

Никакого такого API этот пакет не реализует. После регистрации стороннего клиента и получения sandbox/API спецификации отдельное испытание: один официальный и один Rust-клиент в собственной тестовой комнате, подтверждённые независимые разрешения на один и тот же беззвучный ролик, оба направления host/viewer, смена/очередь/роль, reconnect, права и отказ в доступе. Совпадение player clock недостаточно; для вывода нужны разрешённый контракт и frame measurements. Этот пакет готовит измерительную часть, но не снимает блокер официальной совместимости.
