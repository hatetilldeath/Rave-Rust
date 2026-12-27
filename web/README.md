# Rave Web (PWA + Telegram Mini App + Cloudflare Worker)

Мобильная веб-версия Rave-Rust для iPhone (Safari PWA) и Telegram Mini App. Работает без отдельного VPS и без включённого ПК: статические файлы и лёгкий API/WebSocket прокси разворачиваются на Cloudflare Workers (бесплатный тариф).

## Состав

- `cloudflare.config.ts` — конфигурация `cf` CLI (Workers + Workers Static Assets).
- `worker.ts` — Cloudflare Worker:
  - `/api/rave/*` — подписанный HMAC-SHA256 прокси к `api.red.wemesh.ca` (резерв `api1.a-l-p-a.com`);
  - `/api/yt-search?q=...` — поиск YouTube (InnerTube WEB, без API-ключа);
  - `/ws/mercury` — WebSocket прокси к Mercury (`protoo`, строгий allowlist доменов).
- `public/` — мобильное приложение (`index.html`, `styles.css`, `app.js`, `manifest.json`, `sw.js`, `icon.svg`).

## Быстрый запуск локально (просмотр UI)

```bash
cd web
python -m http.server 8787 --directory public
```

Откройте `http://localhost:8787`. Без подключённого Worker интерфейс работает в режиме предпросмотра с примерами комнат.

## Деплой на Cloudflare Workers

1. Установите `cf` CLI и авторизуйтесь:

```bash
npm install --global cf
cf auth login
```

2. Загрузите секрет подписи (НЕ коммитьте его в Git!) и выполните деплой из папки `web/`:

```bash
cd web
echo "RAVE_HMAC_SECRET=<значение из rave_auth.rs>" > .dev.vars.secret
cf deploy --secrets-file .dev.vars.secret
del .dev.vars.secret
```

## Установка на iPhone и подключение к Telegram

- **Safari PWA:** откройте URL вашего Worker на iPhone -> **Поделиться** -> **На экран «Домой»**.
- **Telegram Mini App:** откройте `@BotFather` -> `/newbot` (или существующий бот) -> `/mybots` -> **Bot Settings** -> **Menu Button** -> **Configure Menu Button** -> укажите HTTPS URL вашего Worker.

## Ограничения iOS Safari

- Первый запуск видео/звука требует одного нажатия (политика автозапуска Safari).
- Нет встроенного браузера сайтов; комнаты создаются через поиск YouTube или вставку ссылки (YouTube, VK Видео, Rutube, Vimeo, SoundCloud, прямой MP4/HLS).
- DRM-сервисы (Netflix, Prime, HBO Max) не воспроизводятся внутри iframe.
