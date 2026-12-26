# Rave-Rust · v0.63.0 (Windows x64)

Лёгкий и быстрый клиент **Rave** для Windows на **Rust + системном Edge WebView2 / Win32** (без Electron и Chromium), с оригинальной иконкой `rave.ico`, нативным установщиком **`Rave-Rust-Setup.exe`** и автообновлением при запуске.

- Бинарник: **~3.0 MB** (`Rave-Rust.exe`)
- Установщик: **~3.0 MB** (`Rave-Rust-Setup.exe`, ярлыки, ассоциация `rave://mesh/...`, деинсталлятор в Windows «Приложения»)
- Релизы: [GitHub Releases](https://github.com/hatetilldeath/Rave-Rust/releases)

## Возможности
- **Встроенный браузер провайдеров (как в оригинальном Rave Desktop):** клик на логотип `YouTube`, `VK Видео`, `Rutube`, `SoundCloud`, `Twitch`, `X`, `Netflix`, `Prime Video`, `HBO Max`, `Crunchyroll`, `Tubi`, `Playlist`, `Google Drive`, `WEB` (Google) или `rave DJ` сразу открывает сайт внутри окна. При переходе на страницу видео комната создаётся и запускается автоматически.
- **Синхронизированный плеер:** YouTube, VK Видео (`vkvideo.ru` / `vk.com` / `vk.ru`), Rutube, Twitch, Vimeo, SoundCloud и прямые MP4/WebM. Панель управления Rave закреплена *под* видео (не перекрывает кнопки VK/YouTube/Rutube), поддерживает громкость и Mute для iframe.
- **Горячие клавиши в комнате:** `Space` — пауза/пуск (лидер), `← / →` — перемотка `±10с` (лидер), `M` — мут, `F` / `F11` — полный экран, `Esc` — закрыть модалку/браузер/фулскрин.
- **Продолжить просмотр и История:** автоматическое сохранение позиции просмотра каждые 5 секунд + серверный `resumePosition`, полоса **«Продолжить просмотр»** вверху лобби, пилюля **`▶ Остановились на MM:SS`** на каждой карточке и запуск комнаты с места остановки в один клик для всех источников.
- **Чат, голос и ЛС (DM):** загрузка фото до 5 МБ (JPG/PNG/WebP) кнопкой, **drag-and-drop** или **`Ctrl+V`**, ответы (`reply`), анимированный индикатор «печатает», эмодзи-пикер с 3 вкладками, очередь и голосование, `activeSpeaker`, **локальный мут** любого участника, удаление сообщений и `READ_RECEIPT` в ЛС, кэш профилей против `HTTP 429`.
- **Профиль и Настройки 1:1:** модалка `ProfileView` с баннером, **цветными флагами `Twemoji Country Flags`**, кнопками **«В друзья»**, «Написать», «Жалоба», «Заблокировать», статистикой, редактированием имени/`@handle`/`bio`, загрузкой аватара, переключателем **18+ (NSFW)**, скрытием локации, чёрным списком и `eco-mode`.
- **Автообновление при запуске:** тихая проверка GitHub Releases с модалкой **«Обновить сейчас»** / **«Позже»** / **«Пропустить»** (прямое скачивание и запуск `Rave-Rust-Setup.exe`).
- **Безопасность:** токен сессии (`parse_session_token`) шифруется через **Windows DPAPI** (`CryptProtectData`), пулинг сессии WinHTTP с лимитом тела 16 МБ, строгая валидация URL/заголовков и `HTTP/1.1 101` в Mercury WS.
- **Классический режим (`--legacy-ui`):** нативный Win32/GDI+ режим для приватных TLS `wire v5` комнат с локальными файлами.

## Быстрый старт и сборка
- Готовая установка: скачайте **`Rave-Rust-Setup.exe`** из [GitHub Releases](https://github.com/hatetilldeath/Rave-Rust/releases).
- Локальный запуск: `START.cmd` или `Rave-Rust.exe` (регистрация протокола `rave://`: `Rave-Rust.exe --register-protocol`).
- Сборка из исходников: `build.cmd` (Visual Studio Build Tools + Rust `x86_64-pc-windows-msvc`, `--offline`).
- Сборка установщика: `installer\build-installer.cmd` → `Rave-Rust-Setup.exe`.

## Тесты
```cmd
cargo test --release --offline
Rave-Rust.exe --ui-smoke watch-demo.mp4
Rave-Rust.exe --backend-smoke
Rave-Rust.exe --chat-smoke
```

## Структура проекта
| Путь | Назначение |
|---|---|
| `rave_ui.rs`, `ui/` | Win32 + WebView2 оболочка, IPC-мост, интерфейс и вшитые ассеты (`ui/assets/`) |
| `rave_picker.rs` | Встроенный Edge WebView2 браузер провайдеров с автодетектом видео |
| `rave_auth.rs`, `http_win.cpp` | Авторизация, DPAPI-хранилище сессии, пулированный WinHTTP |
| `rave_api.rs` | REST API Rave (комнаты, `videos/web/scrape`, друзья, ЛС, лайки, история, загрузка фото) |
| `rave_ws.rs`, `rave_backend.rs`, `rave_rtc.rs` | Mercury/Protoo WS, синхронизация, чат и WebRTC-сигналинг |
| `installer/` | Нативный WinForms установщик `Rave-Rust-Setup.exe` |
| `client.rs`, `server.rs`, `protocol.rs`, `media.cpp`, `native.cpp` | Приватные TLS `wire v5` комнаты (`--legacy-ui`) |
| `docs/` | Техническая документация и архив ранних отчётов (`docs/archive/`) |

> Сессия хранится локально в `%LOCALAPPDATA%\Rave-Rust\rave_auth.json` (токен зашифрован Windows DPAPI) и не попадает в репозиторий.
