<div align="center">

<img src="docs/assets/social-preview.png" alt="Rave-Rust banner" width="100%" />

# Rave-Rust

**Lightweight 3 MB native Windows client for Rave (Rust + Win32 + WebView2, zero Electron) + live Web/iPhone PWA on Cloudflare Workers.**

[English](README.md) · [Русский](README.ru.md)

[![Release](https://img.shields.io/github/v/release/hatetilldeath/Rave-Rust?style=flat-square&color=ffffff&labelColor=111113)](https://github.com/hatetilldeath/Rave-Rust/releases)
[![Binary](https://img.shields.io/badge/Windows%20exe-3.0%20MB-111113?style=flat-square&labelColor=000000)](https://github.com/hatetilldeath/Rave-Rust/releases)
[![Web Demo](https://img.shields.io/badge/Live%20Web%20PWA-rave--web.workers.dev-ffffff?style=flat-square&labelColor=111113)](https://rave-web.rave-web.workers.dev)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64%20%7C%20iOS%20PWA%20%7C%20Telegram-111113?style=flat-square&labelColor=000000)](https://rave-web.rave-web.workers.dev)

[**Download Windows Installer (3.1 MB)**](https://github.com/hatetilldeath/Rave-Rust/releases) · [**Open Web App (iPhone / Browser)**](https://rave-web.rave-web.workers.dev)

</div>

> **Unofficial open-source client.** Built as a fast, lightweight native Windows alternative and a browser/iOS PWA after Rave was removed from the App Store. Not affiliated with Rave / WeMesh Inc.

---

## Benchmark: Rave-Rust vs Official Rave Desktop

Measured on the same Windows 10/11 x64 laptop (12s after launch, idle lobby, full `ParentProcessId` process tree including all helper/GPU/renderer processes):

| Metric | Official Rave Desktop | `Rave-Rust v0.71.0` (Active) | `Rave-Rust v0.71.0` (Minimized) | Savings |
|---|---:|---:|---:|---:|
| **Disk size** | 816.5 MB (`Rave.exe`: 238.9 MB) | **3.03 MB** exe (3.10 MB Setup) | **3.03 MB** exe | **269× smaller** |
| **RAM (Working Set)** | 1,788.1 MB (11 procs) | **470.2 MB** (9 procs) | **341.3 MB** | **3.8× – 5.2× less** |
| **RAM (Private)** | 1,093.8 MB | **254.4 MB** (`Rave-Rust.exe`: 6.1 MB) | **250.3 MB** | **4.3× less** |

---

## Why Rave-Rust?

| | Rave-Rust (Windows) | Rave Web (`web/`) |
|---|---|---|
| **Runtime** | Rust + Win32 + system Edge WebView2 (**no Electron**) | Pure HTML/CSS/JS + Cloudflare Worker (~19 KB) |
| **Size** | **~3.02 MB** exe · **~3.10 MB** Setup installer | Zero install (Safari PWA / Telegram Mini App) |
| **Platform** | Windows 10/11 x64 | iPhone, Android, Desktop browsers, Telegram |
| **Hosting** | Local native app | Free-tier Cloudflare Workers (no VPS required) |
| **Auth Storage** | Local Windows DPAPI (`CryptProtectData`) | Browser `localStorage` + signed Worker proxy |

---

## Screenshots

### Windows Desktop (`Rave-Rust v0.71.0`)

<p align="center">
  <img src="docs/assets/desk-lobby.jpg" alt="Rave-Rust Windows Desktop Lobby" width="100%" />
</p>

### Web App (`rave-web.rave-web.workers.dev`)

<table>
  <tr>
    <td><img src="docs/assets/web-welcome-desk.jpg" alt="Welcome Screen" /></td>
    <td><img src="docs/assets/web-lobby-desk.jpg" alt="Lobby" /></td>
  </tr>
  <tr>
    <td align="center"><sub>Full-screen Welcome & OAuth Login</sub></td>
    <td align="center"><sub>Cinematic Lobby & Platform Shelf</sub></td>
  </tr>
  <tr>
    <td><img src="docs/assets/web-room-desk.jpg" alt="Watch Room Theater Mode" /></td>
    <td><img src="docs/assets/web-profile-desk.jpg" alt="Profile View" /></td>
  </tr>
  <tr>
    <td align="center"><sub>Watch Room Theater v2 + Live Reactions</sub></td>
    <td align="center"><sub>Profile v2 + 26-Week Activity Heatmap</sub></td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="docs/assets/web-pagemeta-desk.jpg" alt="Auto-detected web page metadata and iframe toggle" width="68%" /></td>
  </tr>
  <tr>
    <td colspan="2" align="center"><sub>Auto-detected Movie Site Metadata (<code>/api/page-meta</code>) + Sandboxed Iframe Toggle & <code>hls.js</code></sub></td>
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

## Key Features

### Desktop (`v0.71.0` · Windows x64)
- **Built-in provider browser (Edge WebView2):** click `YouTube`, `VK Video`, `Rutube`, `SoundCloud`, `Twitch`, `X`, `Netflix`, `Prime Video`, `HBO Max`, `Crunchyroll`, `Tubi`, `Playlist`, `Google Drive`, `WEB`, or `rave DJ` inside the app — selecting a video automatically starts the room.
- **Synchronized playback & smart browse bar:** YouTube, VK Video (`vkvideo.ru` / `vk.com` / `vk.ru`), Rutube, Twitch, Vimeo, SoundCloud, and local MP4/WebM with volume/mute sync, `Resync`, and `visibilitychange` recovery.
- **Full Profile & Social:** real `profiles/{uid}` schema (18-week activity heatmap, provider/category breakdowns, top channels, history/top/likes tabs, gallery, live room join, inline bio editor, per-section privacy toggles).
- **Rich Chat, Voice & DMs:** image uploads (drag-and-drop / `Ctrl+V` / picker), reply jump + flash, typing indicators, reactions, audio input/output device pickers (`setSinkId`), live mic test meter (`AnalyserNode`), native Windows notifications.
- **Native Installer & Auto-Update:** `Rave-Rust-Setup.exe` registers `rave://` protocol, shortcuts, uninstaller, and silent GitHub Releases update check (`Update now` / `Later` / `Skip`).
- **Security:** session tokens encrypted at rest via Windows **DPAPI** (`%LOCALAPPDATA%\Rave-Rust\rave_auth.json`), never committed to Git.

### Web / iPhone PWA / Telegram Mini App (`web/`)
- **Live edge proxy:** Cloudflare Worker (`web/worker.ts`) handles HMAC-SHA256 signed API proxying, Mercury/Protoo WebSocket relay, **YouTube + Rutube live search**, **`/api/page-meta`** (auto-detects `og:title`/`og:image`, `windows-1251` charset, and `X-Frame-Options`/`CSP` embed status), Google/VK quick shortcuts, clipboard Paste button, and PWA Share Target (`?url=` / `?text=`).
- **Flexible playback:** YouTube, VK Video, Rutube, Vimeo, SoundCloud, direct MP4/WebM, **`.m3u8` HLS via lazy-loaded `hls.js`** (desktop Chrome/Edge/Firefox + native Safari on iPhone), plus an optional sandboxed iframe toggle for arbitrary embeddable web pages.
- **Real login flows:** Google & Facebook popup login (`rave.io/login.html` + `desktop/session/{uuid}` polling) and Email Magic Link (MojoAuth) with zero secrets in client code.
- **Install on iPhone:** open [rave-web.rave-web.workers.dev](https://rave-web.rave-web.workers.dev) in Safari → **Share** → **Add to Home Screen**.
- **Telegram Mini App:** point `@BotFather` Menu Button to `https://rave-web.rave-web.workers.dev`.

---

## Quick Start

### Windows Desktop
1. Download **`Rave-Rust-Setup.exe`** from [Releases](https://github.com/hatetilldeath/Rave-Rust/releases).
2. Or build from source (Visual Studio Build Tools + Rust `x86_64-pc-windows-msvc`):
   ```cmd
   build.cmd
   cargo test --release --offline
   ```
3. Installer build:
   ```cmd
   installer\build-installer.cmd
   ```

### Web PWA (`web/`)
See [`web/README.md`](web/README.md) for local preview and Cloudflare deployment via `cf` CLI.

```bash
cd web
npm install
npm run dev      # local Vite dev server
npm run deploy   # deploy Worker + static assets to Cloudflare
```

---

## Project Layout

| Path | Description |
|---|---|
| `rave_ui.rs`, `ui/` | Win32 + WebView2 host, IPC bridge, desktop UI & embedded assets |
| `rave_picker.rs` | Built-in WebView2 provider browser with automatic video detection |
| `rave_auth.rs`, `http_win.cpp` | Auth client, DPAPI storage, pooled WinHTTP transport |
| `rave_api.rs`, `rave_ws.rs`, `rave_rtc.rs` | REST API, Mercury/Protoo WS, sync, chat & WebRTC signaling |
| `web/` | Mobile/Desktop PWA, Telegram Mini App & Cloudflare Worker proxy |
| `installer/` | Native WinForms installer (`Rave-Rust-Setup.exe`) |
| `docs/` | Technical docs, screenshots & archived release reports |

---

## Tests

```cmd
cargo test --release --offline
Rave-Rust.exe --ui-smoke watch-demo.mp4
Rave-Rust.exe --backend-smoke
Rave-Rust.exe --chat-smoke
```
