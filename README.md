# Rave-Rust · v0.36.0 (Windows x64)

Лёгкий клиент Rave для Windows на **Rust + системном Edge WebView2 / Win32** (без Electron и Chromium) с оригинальной иконкой `rave.ico` и нативным установщиком **`Rave-Rust-Setup.exe`** (ярлыки, `rave://mesh/...`, деинсталлятор в Windows «Приложения»).

## Возможности
- **Встроенные плееры:** YouTube, VK Видео, Twitch, Vimeo, Rutube, SoundCloud, прямые MP4/WebM.
- **Лобби и история:** фильтры по провайдерам, сортировка (`default`/`viewers`/`newest`), живой поиск, пагинация по `cursor`, история просмотров (`users/self/history`) с поиском по провайдеру, удалением записей и полной очисткой.
- **Официальные комнаты (`mercury` / `protoo`):** создание комнат с YouTube (по ссылке или поиску), поиск YouTube и добавление в очередь прямо внутри комнаты, ответы (`reply`), копирование, черновики по комнатам, лайк/пропуск (`likeskip`), права лидера (`transferleadership`, `kick`, настройки комнаты), индикатор готовности SFU (`getRouterRtpCapabilities`), живой индикатор уровня микрофона (`AudioContext` + `AnalyserNode`) и проверка `Opus`.
- **Друзья, ЛС (DM) и профиль:** заявки, глобальный поиск пользователей, прыжок в комнату друга, приглашения, ЛС (`Wallace` REST + автоопрос, бейдж непрочитанных, звук, черновики по диалогам, `Ctrl+Enter`), просмотр профиля, блокировка прямо из меню участников, загрузка своего аватара (`POST users/self/avatar/upload`), редактирование имени/`@handle`.
- **Настройки:** переключатель **18+ (NSFW)** (`POST users/self/maturity`), скрытие локации (`POST users/self/location`), чёрный список (`users/self/blocks`), компактные карточки, звук уведомлений.
- **Классический режим (`--legacy-ui`):** сохранён нативный Win32/GDI+ режим для приватных TLS `wire v5` комнат с локальными MP4/M4V/WMV.

## Быстрый старт
- Готовый установщик и бинарник: раздел [GitHub Releases](https://github.com/hatetilldeath/Rave-Rust/releases).
- Локальный запуск: `START.cmd` или `Rave-Rust.exe` (регистрация `rave://`: `Rave-Rust.exe --register-protocol`).
- Сборка из исходников: `build.cmd` (Visual Studio Build Tools + Rust `x86_64-pc-windows-msvc`, `--offline`).
- Сборка установщика: `installer\build-installer.cmd` → `Rave-Rust-Setup.exe`.

## Проверки
```cmd
cargo test --release --offline
Rave-Rust.exe --ui-smoke test-pattern.mp4
Rave-Rust.exe --backend-smoke
Rave-Rust.exe --chat-smoke
```

## Основные модули
| Путь | Назначение |
|---|---|
| `rave_ui.rs`, `ui/` | Win32 + WebView2 оболочка, IPC-мост, интерфейс Rave 1.19.1 |
| `rave_auth.rs` | Нативный вход (MojoAuth, Google/FB, Gatekeeper HMAC, сессия) |
| `rave_api.rs` | REST API комнат, друзей, DM, истории, аватара и YouTube |
| `rave_ws.rs`, `rave_backend.rs`, `rave_rtc.rs` | Mercury/Protoo WS, синхронизация, чат и WebRTC-сигналинг |
| `installer/` | Нативный WinForms установщик `Rave-Rust-Setup.exe` |
| `client.rs`, `server.rs`, `protocol.rs`, `media.cpp`, `native.cpp` | Приватные TLS `wire v5` комнаты (`--legacy-ui`) |

## Документация и архив
Техническая документация перенесена в [`docs/`](docs/), а исторические отчёты старых сборок (`v0.7`–`v0.18`) — в [`docs/archive/`](docs/archive/).

> Сессия пользователя хранится локально в `%LOCALAPPDATA%\Rave-Rust\rave_auth.json` и не попадает в репозиторий.
