<div align="center">

<img src="docs/assets/social-preview.png" alt="Rave-Rust banner" width="100%" />

# Rave-Rust

**Лёгкий нативный клиент Rave для Windows на 3 МБ (Rust + Win32 + WebView2, без Electron) + живая веб-версия для iPhone и Telegram на Cloudflare Workers.**

[English](README.md) · [Русский](README.ru.md)

[![Release](https://img.shields.io/github/v/release/hatetilldeath/Rave-Rust?style=flat-square&color=ffffff&labelColor=111113)](https://github.com/hatetilldeath/Rave-Rust/releases)
[![Binary](https://img.shields.io/badge/Windows%20exe-3.0%20MB-111113?style=flat-square&labelColor=000000)](https://github.com/hatetilldeath/Rave-Rust/releases)
[![Web Demo](https://img.shields.io/badge/Live%20Web%20PWA-rave--web.workers.dev-ffffff?style=flat-square&labelColor=111113)](https://rave-web.rave-web.workers.dev)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64%20%7C%20iOS%20PWA%20%7C%20Telegram-111113?style=flat-square&labelColor=000000)](https://rave-web.rave-web.workers.dev)

[**Скачать установщик Windows (3.1 MB)**](https://github.com/hatetilldeath/Rave-Rust/releases) · [**Открыть веб-версию (iPhone / браузер)**](https://rave-web.rave-web.workers.dev)

</div>

> **Неофициальный open-source клиент.** Создан как быстрая альтернатива на Rust без Electron для Windows и как веб/PWA-клиент для iPhone после удаления Rave из App Store. Проект не связан с Rave / WeMesh Inc.

---

## Замер памяти: Rave-Rust vs обычный Rave Desktop

Замер на одном и том же ноутбуке Windows x64 (12 сек после запуска в лобби, полное дерево процессов `ParentProcessId` со всеми GPU/renderer/utility процессами):

| Метрика | Обычный Rave Desktop | `Rave-Rust v0.71.0` (активный) | `Rave-Rust v0.71.0` (свёрнут) | Разница |
|---|---:|---:|---:|---:|
| **Размер на диске** | 816.5 MB (`Rave.exe`: 238.9 MB) | **3.03 MB** exe (3.10 MB Setup) | **3.03 MB** exe | **в 269× меньше** |
| **Оперативка (Working Set)** | 1,788.1 MB (11 проц.) | **470.2 MB** (9 проц.) | **341.3 MB** | **в 3.8× – 5.2× меньше** |
| **Оперативка (Private)** | 1,093.8 MB | **254.4 MB** (`Rave-Rust.exe`: 6.1 MB) | **250.3 MB** | **в 4.3× меньше** |

---

## Чем хорош Rave-Rust

| | Rave-Rust (Windows) | Rave Web (`web/`) |
|---|---|---|
| **Стек** | Rust + Win32 + системный Edge WebView2 (**без Electron**) | Чистый HTML/CSS/JS + Cloudflare Worker (~19 KB) |
| **Размер** | **~3.02 MB** exe · **~3.10 MB** Setup | Без установки (Safari PWA / Telegram Mini App) |
| **Платформы** | Windows 10/11 x64 | iPhone, Android, браузеры на ПК, Telegram |
| **Хостинг** | Локальное приложение | Бесплатный тариф Cloudflare Workers (без VPS) |
| **Хранение сессии** | Windows DPAPI (`CryptProtectData`) | `localStorage` браузера + подписанный прокси Worker |

---

## Скриншоты

### Десктоп Windows (`Rave-Rust v0.71.0`)

<p align="center">
  <img src="docs/assets/desk-lobby.jpg" alt="Лобби десктопного Rave-Rust для Windows" width="100%" />
</p>

### Веб-версия (`rave-web.rave-web.workers.dev`)

<table>
  <tr>
    <td><img src="docs/assets/web-welcome-desk.jpg" alt="Главное меню входа" /></td>
    <td><img src="docs/assets/web-lobby-desk.jpg" alt="Лобби" /></td>
  </tr>
  <tr>
    <td align="center"><sub>Главное меню входа (Google / Facebook / Email)</sub></td>
    <td align="center"><sub>Кинематографичное лобби и лента платформ</sub></td>
  </tr>
  <tr>
    <td><img src="docs/assets/web-room-desk.jpg" alt="Комната просмотра" /></td>
    <td><img src="docs/assets/web-profile-desk.jpg" alt="Профиль" /></td>
  </tr>
  <tr>
    <td align="center"><sub>Комната просмотра Theater v2 и реакции</sub></td>
    <td align="center"><sub>Профиль v2 и 26-недельная тепловая карта</sub></td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="docs/assets/web-pagemeta-desk.jpg" alt="Автоопределение заголовка сайта и переключатель iframe" width="68%" /></td>
  </tr>
  <tr>
    <td colspan="2" align="center"><sub>Автоопределение названия/обложки сайта (<code>/api/page-meta</code>) + режим iframe и <code>hls.js</code></sub></td>
  </tr>
</table>

### iPhone PWA (`390×844`)

<p align="center">
  <img src="docs/assets/web-welcome-mob.jpg" width="240" alt="iPhone Welcome" />
  &nbsp;&nbsp;
  <img src="docs/assets/web-room-mob.jpg" width="240" alt="iPhone Watch Room" />
  &nbsp;&nbsp;
  <img src="docs/assets/web-dm-mob.jpg" width="240" alt="iPhone DM" />
</p>

---

## Основные возможности

### Десктоп (`v0.71.0` · Windows x64)
- **Встроенный браузер провайдеров (Edge WebView2):** `YouTube`, `VK Видео`, `Rutube`, `SoundCloud`, `Twitch`, `X`, `Netflix`, `Prime Video`, `HBO Max`, `Crunchyroll`, `Tubi`, `Playlist`, `Google Drive`, `WEB` и `rave DJ` прямо внутри окна.
- **Синхронизация и умная адресная строка:** YouTube, VK Видео, Rutube, Twitch, Vimeo, SoundCloud и локальные MP4/WebM с синхронизацией громкости/Mute, кнопкой `Синхр.` и автовосстановлением при возврате на вкладку.
- **Полноценные профили:** реальная схема `profiles/{uid}` (тепловая карта за 18 недель, платформы, жанры, топ каналов, вкладки истории/топа/лайков, галерея, вход в текущую комнату друга, редактирование `bio` и приватности).
- **Чат, звук и ЛС:** фото drag-and-drop / `Ctrl+V`, переход к цитате ответа с подсветкой, индикатор набора, выбор микрофона/динамиков (`setSinkId`), живой тест-метр микрофона, нативные уведомления Windows.
- **Установщик и автообновление:** `Rave-Rust-Setup.exe` (ярлыки, `rave://`, деинсталлятор) и тихая проверка GitHub Releases при запуске.
- **Безопасность:** токен шифруется Windows **DPAPI** (`%LOCALAPPDATA%\Rave-Rust\rave_auth.json`) и не попадает в Git.

### Веб-версия / iPhone PWA / Telegram Mini App (`web/`)
- **Облачный прокси без VPS:** Cloudflare Worker (`web/worker.ts`) проксирует подписанный HMAC-SHA256 API Rave, Mercury/Protoo WebSocket, **живой поиск YouTube и Rutube**, **`/api/page-meta`** (автоопределение `og:title`/`og:image`, кодировок вроде `windows-1251` и заголовков встраивания `X-Frame-Options`/`CSP`), быстрые переходы в Google/VK, кнопку **«Вставить»** и **Web Share Target** (`?url=` / `?text=`).
- **Гибкое воспроизведение:** YouTube, VK Видео, Rutube, Vimeo, SoundCloud, прямые MP4/WebM, **`.m3u8` (HLS) через ленивый `hls.js`** (Chrome/Edge/Firefox на ПК + нативный Safari на iPhone) и переключатель **«Открыть сайт здесь»** для встраиваемых сайтов.
- **Настоящий вход без копирования токена:** окно Google / Facebook (`rave.io/login.html` + `desktop/session/{uuid}`) и Email Magic Link (MojoAuth).
- **Установка на iPhone:** открой [rave-web.rave-web.workers.dev](https://rave-web.rave-web.workers.dev) в Safari → **Поделиться** → **На экран «Домой»**.
- **Telegram Mini App:** укажи `https://rave-web.rave-web.workers.dev` в `@BotFather` → **Bot Settings** → **Menu Button**.

---

## Быстрый старт

### Десктоп (Windows)
1. Скачай **`Rave-Rust-Setup.exe`** из [Releases](https://github.com/hatetilldeath/Rave-Rust/releases).
2. Или собери из исходников (Visual Studio Build Tools + Rust `x86_64-pc-windows-msvc`):
   ```cmd
   build.cmd
   cargo test --release --offline
   ```
3. Сборка установщика:
   ```cmd
   installer\build-installer.cmd
   ```

### Веб-версия (`web/`)
Подробная инструкция по запуску и деплою — в [`web/README.md`](web/README.md).

```bash
cd web
npm install
npm run dev      # локальный запуск Vite
npm run deploy   # деплой Worker + статики на Cloudflare
```

---

## Структура проекта

| Путь | Назначение |
|---|---|
| `rave_ui.rs`, `ui/` | Оболочка Win32 + WebView2, IPC-мост, интерфейс и вшитые ассеты |
| `rave_picker.rs` | Встроенный браузер провайдеров с автодетектом видео |
| `rave_auth.rs`, `http_win.cpp` | Авторизация, DPAPI-хранилище, пулированный WinHTTP |
| `rave_api.rs`, `rave_ws.rs`, `rave_rtc.rs` | REST API, Mercury/Protoo WS, синхронизация, чат и WebRTC |
| `web/` | Мобильная/ПК веб-версия PWA, Telegram Mini App и Cloudflare Worker |
| `installer/` | Нативный установщик `Rave-Rust-Setup.exe` |
| `docs/` | Документация, скриншоты и архив старых отчётов |

---

## Тесты

```cmd
cargo test --release --offline
Rave-Rust.exe --ui-smoke watch-demo.mp4
Rave-Rust.exe --backend-smoke
Rave-Rust.exe --chat-smoke
```
