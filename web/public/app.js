(() => {
  "use strict";

  const $ = (id) => document.getElementById(id);
  const STORAGE_SESSION = "rave_web_session";
  const STORAGE_RESUME = "rave_web_resume";

  const state = {
    view: "lobby",
    source: "all",
    query: "",
    apiLive: false,
    session: loadSession(),
    rooms: [],
    activeRoom: null,
    ws: null,
    wsSeq: 1,
    playing: false,
    posMs: 0,
    durMs: 0,
    chatMessages: [],
    replyTarget: null,
    friends: [],
    dmThreads: [],
    activeDmId: null,
    dmMessages: [],
    viewingUid: null,
    profileData: null,
    profileVideoTab: "history",
  };

  // Telegram Mini App integration
  try {
    const tg = window.Telegram && window.Telegram.WebApp;
    if (tg) {
      tg.ready();
      tg.expand();
      if (typeof tg.setHeaderColor === "function") tg.setHeaderColor("#0a0b0f");
      if (typeof tg.setBackgroundColor === "function") tg.setBackgroundColor("#0a0b0f");
    }
  } catch { /* ignore outside Telegram */ }

  if ("serviceWorker" in navigator) {
    window.addEventListener("load", () => {
      navigator.serviceWorker.register("/sw.js").catch(() => {});
    });
  }

  function esc(v) {
    return String(v ?? "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;")
      .replace(/'/g, "&#39;");
  }

  function safeUrl(raw) {
    const s = String(raw || "").trim();
    if (!s) return "";
    if (s.startsWith("/") && !s.startsWith("//")) return s;
    try {
      const u = new URL(s);
      return u.protocol === "https:" || u.protocol === "http:" ? u.toString() : "";
    } catch {
      return "";
    }
  }

  function fmtTime(sec) {
    const s = Math.max(0, Math.floor(Number(sec) || 0));
    const h = Math.floor(s / 3600);
    const m = Math.floor((s % 3600) / 60);
    const r = s % 60;
    const p = (n) => String(n).padStart(2, "0");
    return h > 0 ? `${h}:${p(m)}:${p(r)}` : `${p(m)}:${p(r)}`;
  }

  function fmtMinutes(min) {
    const m = Number(min);
    if (!Number.isFinite(m) || m < 0) return "0 мин";
    if (m < 60) return `${Math.round(m)} мин`;
    return `${Math.round(m / 60)} ч`;
  }

  let toastTimer = 0;
  function showToast(msg) {
    const el = $("toast");
    if (!el) return;
    el.textContent = String(msg || "");
    el.classList.remove("hidden");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.add("hidden"), 2600);
  }

  function loadSession() {
    try {
      const raw = localStorage.getItem(STORAGE_SESSION);
      return raw ? JSON.parse(raw) : null;
    } catch {
      return null;
    }
  }

  function saveSession(sess) {
    state.session = sess;
    try {
      if (sess) localStorage.setItem(STORAGE_SESSION, JSON.stringify(sess));
      else localStorage.removeItem(STORAGE_SESSION);
    } catch { /* ignore */ }
    updateHeaderAvatar();
  }

  function updateHeaderAvatar() {
    const box = $("header-avatar-inner");
    if (!box) return;
    const name = state.session?.name || "В";
    const av = safeUrl(state.session?.avatar || "");
    if (av) box.innerHTML = `<img src="${esc(av)}" alt="" />`;
    else box.textContent = name.trim().charAt(0).toUpperCase() || "В";
  }

  function parseYouTubeId(raw) {
    const s = safeUrl(raw);
    if (!s) return null;
    try {
      const u = new URL(s);
      if (u.hostname === "youtu.be") {
        const id = u.pathname.replace(/^\/+/, "").split("/")[0];
        return /^[a-zA-Z0-9_-]{11}$/.test(id) ? id : null;
      }
      if (u.hostname.endsWith("youtube.com")) {
        const v = u.searchParams.get("v");
        if (v && /^[a-zA-Z0-9_-]{11}$/.test(v)) return v;
        const m = u.pathname.match(/\/(?:shorts|embed|live)\/([a-zA-Z0-9_-]{11})/);
        return m ? m[1] : null;
      }
    } catch { /* ignore */ }
    return null;
  }

  function parseVkEmbed(raw) {
    const s = safeUrl(raw);
    if (!s) return null;
    try {
      const u = new URL(s);
      if (!/(vkvideo\.ru|vk\.com|vk\.ru)$/i.test(u.hostname)) return null;
      const z = u.searchParams.get("z") || "";
      const m = `${z} ${u.pathname}`.match(/video(-?\d+)_(\d+)/);
      return m ? `https://vkvideo.ru/video_ext.php?oid=${m[1]}&id=${m[2]}&hd=2` : null;
    } catch {
      return null;
    }
  }

  function parseRutubeEmbed(raw) {
    const s = safeUrl(raw);
    if (!s) return null;
    try {
      const u = new URL(s);
      if (!u.hostname.endsWith("rutube.ru")) return null;
      const m = u.pathname.match(/\/(?:video|shorts|play\/embed)\/([a-zA-Z0-9_-]{10,48})/);
      return m ? `https://rutube.ru/play/embed/${m[1]}/` : null;
    } catch {
      return null;
    }
  }

  function parseVimeoEmbed(raw) {
    const s = safeUrl(raw);
    if (!s) return null;
    try {
      const u = new URL(s);
      if (!u.hostname.endsWith("vimeo.com")) return null;
      const m = u.pathname.match(/\/(\d{5,14})/);
      return m ? `https://player.vimeo.com/video/${m[1]}` : null;
    } catch {
      return null;
    }
  }

  function detectProvider(raw) {
    const s = String(raw || "").toLowerCase();
    if (parseYouTubeId(raw) || s.includes("youtube") || s.includes("youtu.be")) return "youtube";
    if (parseVkEmbed(raw) || s.includes("vkvideo") || s.includes("vk.com") || s.includes("vk.ru")) return "vk";
    if (parseRutubeEmbed(raw) || s.includes("rutube")) return "rutube";
    if (s.includes("twitch.tv")) return "twitch";
    if (s.includes("soundcloud.com")) return "soundcloud";
    if (parseVimeoEmbed(raw) || s.includes("vimeo")) return "vimeo";
    return "web";
  }

  function providerLabel(p) {
    const map = {
      youtube: "YouTube",
      vk: "VK Видео",
      rutube: "Rutube",
      twitch: "Twitch",
      soundcloud: "SoundCloud",
      crunchyroll: "Crunchyroll",
      netflix: "Netflix",
      prime: "Prime Video",
      vimeo: "Vimeo",
      web: "Веб",
    };
    return map[String(p || "").toLowerCase()] || "Видео";
  }

  function makeSvgPoster(title, a, b, c) {
    const safeT = esc(String(title || "Rave").slice(0, 26));
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 360" preserveAspectRatio="xMidYMid slice">
      <defs>
        <linearGradient id="g${a.slice(1)}" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stop-color="${a}"/>
          <stop offset="100%" stop-color="${b}"/>
        </linearGradient>
      </defs>
      <rect width="640" height="360" fill="url(#g${a.slice(1)})"/>
      <circle cx="510" cy="96" r="140" fill="${c}" opacity="0.22"/>
      <circle cx="120" cy="300" r="180" fill="${c}" opacity="0.14"/>
      <text x="36" y="314" fill="#f4f5f7" font-family="Golos Text, sans-serif" font-size="30" font-weight="700" opacity="0.92">${safeT}</text>
    </svg>`;
  }

  const AV_COLORS = ["#3b4c6b", "#6b434b", "#3d5c55", "#5a4973", "#6b5a3d", "#405975"];
  const DEMO_ROOMS = [
    {
      id: "demo-1",
      title: "Интерстеллар: разбор сцен и научные детали",
      provider: "youtube",
      url: "https://www.youtube.com/watch?v=aqz-KE-bpKQ",
      thumb: "/posters/scifi.jpg",
      users: 14,
      avatars: ["А", "Д", "М"],
    },
    {
      id: "demo-2",
      title: "Ночная акустика в лофте: живая сессия",
      provider: "soundcloud",
      url: "https://soundcloud.com/forss/flickermood",
      thumb: "/posters/acoustic.jpg",
      users: 8,
      avatars: ["К", "Н", "Р"],
    },
    {
      id: "demo-3",
      title: "Стендап вечер: лучшие выступления сезона",
      provider: "vk",
      url: "https://vkvideo.ru/",
      thumb: "/posters/show.jpg",
      users: 23,
      avatars: ["С", "Т", "И"],
    },
    {
      id: "demo-4",
      title: "Космос и телескопы: документальный выпуск",
      provider: "rutube",
      url: "https://rutube.ru/",
      thumb: "/posters/cosmos.jpg",
      users: 6,
      avatars: ["Л", "О"],
    },
    {
      id: "demo-5",
      title: "Гранд-финал турнира: повтор главной сцены",
      provider: "twitch",
      url: "https://www.twitch.tv/",
      thumb: "/posters/esports.jpg",
      users: 19,
      avatars: ["В", "Е", "Г"],
    },
    {
      id: "demo-6",
      title: "Летняя станция у моря: вечерний аниме-марафон",
      provider: "crunchyroll",
      url: "https://www.youtube.com/watch?v=YE7VzlLtp-4",
      thumb: "/posters/anime.jpg",
      users: 11,
      avatars: ["Ю", "П", "Ф"],
    },
  ];

  async function apiFetch(path, opts = {}) {
    const headers = { "Content-Type": "application/json", ...(opts.headers || {}) };
    if (state.session?.token) {
      headers.Authorization = `bearer ${state.session.token}`;
    }
    if (state.session?.ssaid) {
      headers["X-Rave-SSAID"] = state.session.ssaid;
    }
    const resp = await fetch(`/api/rave/${path}`, { ...opts, headers });
    const text = await resp.text();
    let json = null;
    try { json = JSON.parse(text); } catch { /* plain text */ }
    if (!resp.ok) {
      throw new Error(json?.error?.message || json?.error || `HTTP ${resp.status}`);
    }
    return json;
  }

  async function checkEdgeHealth() {
    try {
      const resp = await fetch("/api/health");
      if (!resp.ok) return false;
      const j = await resp.json();
      state.apiLive = Boolean(j && j.ok && j.signed);
      return state.apiLive;
    } catch {
      state.apiLive = false;
      return false;
    }
  }

  function normalizeMeshList(payload) {
    const arr = Array.isArray(payload?.data)
      ? payload.data
      : Array.isArray(payload?.meshes)
        ? payload.meshes
        : Array.isArray(payload)
          ? payload
          : [];
    return arr.map((item) => {
      const m = item?.mesh || item || {};
      const users = Array.isArray(item?.users) ? item.users.length : Number(m.usersCount || 0);
      const url = safeUrl(m.videoUrl || m.url || "");
      return {
        id: String(m.id || m.meshId || ""),
        title: m.videoTitle || m.title || "Комната Rave",
        provider: String(m.videoProvider || detectProvider(url)).toLowerCase(),
        url,
        thumb: safeUrl(m.videoThumbnail || m.thumbnail || ""),
        users: Number.isFinite(users) ? users : 0,
        server: m.server || "",
      };
    }).filter((r) => r.id);
  }

  async function loadRooms() {
    const notice = $("mode-notice");
    if (state.apiLive && state.session?.token) {
      notice.classList.add("hidden");
      try {
        const res = await apiFetch("meshes/self?includeEmpty=false&limit=30");
        const list = normalizeMeshList(res);
        state.rooms = list.length ? list : DEMO_ROOMS;
        renderLobby();
        return;
      } catch (err) {
        notice.textContent = `Не удалось загрузить комнаты с сервера (${err.message}). Показан предпросмотр.`;
        notice.classList.remove("hidden");
      }
    } else if (state.apiLive && !state.session?.token) {
      notice.textContent = "Войдите в аккаунт Rave (иконка справа вверху), чтобы видеть живые комнаты и друзей.";
      notice.classList.remove("hidden");
    } else {
      notice.textContent = "Локальный режим предпросмотра. Подключите Cloudflare Worker для живых комнат Rave.";
      notice.classList.remove("hidden");
    }
    state.rooms = DEMO_ROOMS;
    renderLobby();
  }

  function renderContinue() {
    let map = {};
    try { map = JSON.parse(localStorage.getItem(STORAGE_RESUME) || "{}"); } catch { /* ignore */ }
    const entries = Object.values(map)
      .filter((x) => x && x.url && x.title)
      .sort((a, b) => (b.at || 0) - (a.at || 0))
      .slice(0, 4);
    const sec = $("continue-section");
    const grid = $("continue-grid");
    if (!entries.length) {
      sec.classList.add("hidden");
      return;
    }
    sec.classList.remove("hidden");
    grid.innerHTML = entries.map((e) => {
      const pct = e.durMs > 0 ? Math.min(100, Math.round((e.posMs / e.durMs) * 100)) : 0;
      const thumb = safeUrl(e.thumb || "");
      return `<button type="button" class="continue-item" data-resume-url="${esc(e.url)}" data-resume-title="${esc(e.title)}">
        ${thumb ? `<img class="continue-thumb" src="${esc(thumb)}" alt="" loading="lazy" />` : `<div class="continue-thumb"></div>`}
        <div class="continue-meta">
          <div class="continue-title">${esc(e.title)}</div>
          <div class="continue-sub">${esc(fmtTime((e.posMs || 0) / 1000))}</div>
          <div class="progress-track"><div class="progress-fill" style="width:${pct}%"></div></div>
        </div>
      </button>`;
    }).join("");
  }

  function renderLobby() {
    renderContinue();
    const q = state.query.trim().toLowerCase();
    const src = state.source;
    const list = state.rooms.filter((r) => {
      if (src !== "all" && !r.provider.includes(src)) return false;
      if (q && !r.title.toLowerCase().includes(q) && !r.provider.toLowerCase().includes(q)) return false;
      return true;
    });
    const grid = $("room-grid");
    if (!list.length) {
      grid.innerHTML = `<div class="empty-state">По этому фильтру комнат пока нет.</div>`;
      return;
    }
    grid.innerHTML = list.map((r) => {
      const media = r.thumb
        ? `<img src="${esc(r.thumb)}" alt="" loading="lazy" />`
        : `<img src="/posters/scifi.jpg" alt="" loading="lazy" />`;
      const avs = Array.isArray(r.avatars) && r.avatars.length ? r.avatars : ["А", "Д"];
      const extra = Math.max(0, (r.users || 0) - avs.length);
      const stackHtml = `<span class="avatar-stack" aria-hidden="true">${avs.slice(0, 3).map((ch, idx) =>
        `<span class="av-dot" style="background:${AV_COLORS[(idx + r.id.length) % AV_COLORS.length]}">${esc(ch)}</span>`
      ).join("")}${extra > 0 ? `<span class="av-dot av-dot-more">+${extra}</span>` : ""}</span>`;
      return `<button type="button" class="room-card" data-room-id="${esc(r.id)}">
        <div class="room-thumb-wrap">${media}</div>
        <div class="room-info">
          <div class="room-card-title">${esc(r.title)}</div>
          <div class="room-foot">
            <span class="room-card-meta">${esc(providerLabel(r.provider))} · ${r.users} зрителей</span>
            ${stackHtml}
          </div>
        </div>
      </button>`;
    }).join("");
  }

  function saveResume(room) {
    if (!room?.url || !room?.title) return;
    try {
      const map = JSON.parse(localStorage.getItem(STORAGE_RESUME) || "{}");
      map[room.url] = {
        url: room.url,
        title: room.title,
        thumb: room.thumb || "",
        posMs: state.posMs,
        durMs: state.durMs,
        at: Date.now(),
      };
      localStorage.setItem(STORAGE_RESUME, JSON.stringify(map));
    } catch { /* ignore */ }
  }

  function renderPlayerEmbed(url) {
    const stage = $("player-stage");
    const yt = parseYouTubeId(url);
    const vk = parseVkEmbed(url);
    const rt = parseRutubeEmbed(url);
    const vm = parseVimeoEmbed(url);
    const isDirect = /\.(mp4|webm|m3u8)(\?|$)/i.test(url);

    if (yt) {
      stage.innerHTML = `<iframe src="https://www.youtube.com/embed/${yt}?enablejsapi=1&playsinline=1&rel=0" allow="autoplay; encrypted-media; picture-in-picture; fullscreen" allowfullscreen></iframe>`;
      $("btn-tap-play").classList.remove("hidden");
    } else if (vk) {
      stage.innerHTML = `<iframe src="${esc(vk)}" allow="autoplay; encrypted-media; fullscreen; picture-in-picture" allowfullscreen></iframe>`;
      $("btn-tap-play").classList.add("hidden");
    } else if (rt) {
      stage.innerHTML = `<iframe src="${esc(rt)}" allow="autoplay; fullscreen; picture-in-picture" allowfullscreen></iframe>`;
      $("btn-tap-play").classList.add("hidden");
    } else if (vm) {
      stage.innerHTML = `<iframe src="${esc(vm)}" allow="autoplay; fullscreen; picture-in-picture" allowfullscreen></iframe>`;
      $("btn-tap-play").classList.add("hidden");
    } else if (isDirect) {
      stage.innerHTML = `<video id="direct-video" src="${esc(safeUrl(url))}" playsinline controls></video>`;
      $("btn-tap-play").classList.add("hidden");
    } else if (url.includes("soundcloud.com")) {
      const sc = `https://w.soundcloud.com/player/?url=${encodeURIComponent(url)}&color=%23f4f5f7&visual=true`;
      stage.innerHTML = `<iframe src="${esc(sc)}" allow="autoplay" allowfullscreen></iframe>`;
      $("btn-tap-play").classList.add("hidden");
    } else {
      stage.innerHTML = makeSvgPoster("Откройте ссылку в приложении", "#172033", "#0b0d14", "#60a5fa");
      $("btn-tap-play").classList.add("hidden");
    }
  }

  function postPlayerCommand(play, seekSec) {
    const iframe = $("player-stage")?.querySelector("iframe");
    const vid = $("player-stage")?.querySelector("video");
    if (vid) {
      if (typeof seekSec === "number") {
        try { vid.currentTime = seekSec; } catch { /* ignore */ }
      }
      if (play) vid.play().catch(() => {});
      else vid.pause();
      return;
    }
    if (!iframe || !iframe.contentWindow) return;
    const src = iframe.getAttribute("src") || "";
    const cw = iframe.contentWindow;
    if (src.includes("youtube.com/embed/")) {
      try {
        cw.postMessage(JSON.stringify({ event: "command", func: play ? "playVideo" : "pauseVideo", args: [] }), "https://www.youtube.com");
        if (typeof seekSec === "number") {
          cw.postMessage(JSON.stringify({ event: "command", func: "seekTo", args: [seekSec, true] }), "https://www.youtube.com");
        }
      } catch { /* ignore */ }
    } else if (src.includes("rutube.ru/play/embed/")) {
      try {
        cw.postMessage(JSON.stringify({ type: play ? "player:play" : "player:pause", data: {} }), "https://rutube.ru");
        if (typeof seekSec === "number") {
          cw.postMessage(JSON.stringify({ type: "player:setCurrentTime", data: { time: seekSec } }), "https://rutube.ru");
        }
      } catch { /* ignore */ }
    } else if (src.includes("vkvideo.ru/video_ext.php")) {
      try {
        cw.postMessage(JSON.stringify({ method: play ? "play" : "pause" }), "*");
        if (typeof seekSec === "number") {
          cw.postMessage(JSON.stringify({ method: "seek", time: seekSec }), "*");
        }
      } catch { /* ignore */ }
    }
  }

  function connectMercury(room) {
    if (state.ws) {
      try { state.ws.close(); } catch { /* ignore */ }
      state.ws = null;
    }
    if (!state.apiLive || !room.server || !state.session?.userId) return;
    const proto = location.protocol === "https:" ? "wss:" : "ws:";
    const peerId = `${state.session.userId}_raveweb-${Math.floor(Math.random() * 9999)}`;
    const wsUrl = `${proto}//${location.host}/ws/mercury?server=${encodeURIComponent(room.server)}&roomId=${encodeURIComponent(room.id)}&peerId=${encodeURIComponent(peerId)}`;
    try {
      const ws = new WebSocket(wsUrl, "protoo");
      state.ws = ws;
      ws.addEventListener("message", (ev) => {
        let msg = null;
        try { msg = JSON.parse(ev.data); } catch { return; }
        if (msg?.notification && msg.method === "state") {
          const d = msg.data || {};
          state.playing = Boolean(d.play);
          if (typeof d.position === "number") state.posMs = d.position;
          postPlayerCommand(state.playing, Math.floor(state.posMs / 1000));
          updateRoomControls();
        } else if (msg?.notification && (msg.method === "say" || msg.method === "chat")) {
          const d = msg.data || {};
          state.chatMessages.push({
            id: String(d.id || Date.now()),
            uid: d.from || d.userId || 0,
            name: d.name || "Участник",
            text: d.text || d.message || "",
            replyText: d.replyText || "",
            time: new Date().toLocaleTimeString("ru-RU", { hour: "2-digit", minute: "2-digit" }),
          });
          renderChat();
        }
      });
    } catch { /* ignore ws error */ }
  }

  const DEMO_FRIENDS = [
    { id: 124689390, name: "Карина", handle: "@karinkkkkk", online: true, status: "Смотрит: Интерстеллар", hours: 126, color: "#5a4973" },
    { id: 201944112, name: "Артём", handle: "@artem_cinema", online: true, status: "В сети", hours: 64, color: "#3b4c6b" },
    { id: 309811405, name: "Данияр", handle: "@dan_kz", online: false, status: "Был 40 мин назад", hours: 48, color: "#3d5c55" },
    { id: 412055821, name: "София", handle: "@sofia_vibes", online: true, status: "Слушает SoundCloud", hours: 31, color: "#6b434b" },
  ];

  const DEMO_DMS = {
    "dm-1": {
      id: "dm-1",
      name: "Карина",
      handle: "@karinkkkkk",
      color: "#5a4973",
      messages: [
        { own: false, text: "Зайдёшь сегодня на вечерний кинопоказ?", time: "21:14" },
        { own: true, text: "Да, через 10 минут запущу комнату!", time: "21:16" },
        { own: false, text: "Огонь, закинь ссылку сюда как создашь", time: "21:17" },
      ],
    },
    "dm-2": {
      id: "dm-2",
      name: "Артём",
      handle: "@artem_cinema",
      color: "#3b4c6b",
      messages: [
        { own: false, text: "Посмотри повтор гранд-финала, там крутой камбэк", time: "19:42" },
        { own: true, text: "Окей, добавил в историю", time: "19:50" },
      ],
    },
  };

  const DEMO_PROFILE = {
    name: "Кирилл",
    handle: "@qwezz_ezz",
    country: "KZ",
    joined: "2023",
    online: true,
    bio: "Вечерние кинопоказы, документалки о космосе и хорошая музыка с друзьями.",
    friends: 12,
    minutes: 16188,
    longestSession: 2039,
    maxHosted: 14,
    providers: [
      ["VK Видео", 7392],
      ["YouTube", 4519],
      ["Rutube", 1240],
      ["SoundCloud", 890],
      ["Twitch", 412],
    ],
    genres: ["Анимация", "Фантастика", "Комедия", "Боевик", "Драма", "Документальное"],
    videos: {
      history: [
        { title: "Интерстеллар: разбор сцен", prov: "YouTube", thumb: "/posters/scifi.jpg", url: "https://www.youtube.com/watch?v=aqz-KE-bpKQ" },
        { title: "Ночная акустика в лофте", prov: "SoundCloud", thumb: "/posters/acoustic.jpg", url: "https://soundcloud.com/forss/flickermood" },
        { title: "Стендап вечер: сезон", prov: "VK Видео", thumb: "/posters/show.jpg", url: "https://vkvideo.ru/" },
        { title: "Космос и телескопы", prov: "Rutube", thumb: "/posters/cosmos.jpg", url: "https://rutube.ru/" },
      ],
      topVideos: [
        { title: "Гранд-финал турнира", prov: "Twitch", thumb: "/posters/esports.jpg", url: "https://www.twitch.tv/" },
        { title: "Летняя станция у моря", prov: "Crunchyroll", thumb: "/posters/anime.jpg", url: "https://www.youtube.com/watch?v=YE7VzlLtp-4" },
      ],
    },
  };

  function seedDemoContinue() {
    try {
      const existing = JSON.parse(localStorage.getItem(STORAGE_RESUME) || "{}");
      if (Object.keys(existing).length === 0) {
        localStorage.setItem(STORAGE_RESUME, JSON.stringify({
          "https://www.youtube.com/watch?v=aqz-KE-bpKQ": {
            url: "https://www.youtube.com/watch?v=aqz-KE-bpKQ",
            title: "Интерстеллар: разбор сцен",
            thumb: "/posters/scifi.jpg",
            posMs: 1455000,
            durMs: 3600000,
            at: Date.now(),
          },
          "https://rutube.ru/": {
            url: "https://rutube.ru/",
            title: "Космос и телескопы",
            thumb: "/posters/cosmos.jpg",
            posMs: 820000,
            durMs: 2400000,
            at: Date.now() - 3600000,
          },
        }));
      }
    } catch { /* ignore */ }
  }

  function openRoom(room) {
    state.activeRoom = room;
    state.muted = false;
    state.chatMessages = [
      {
        id: "m-1",
        uid: 124689390,
        name: "Карина",
        color: "#5a4973",
        text: "О, звук отличный! Включай на счёт три",
        time: "22:01",
        rx: { "👍": 2 },
      },
      {
        id: "m-2",
        uid: 201944112,
        name: "Артём",
        color: "#3b4c6b",
        text: "Ждём ещё Данияра, он сейчас подключится",
        replyText: "Карина: О, звук отличный!",
        time: "22:02",
        rx: { "❤️": 1 },
      },
    ];
    state.playing = false;
    state.posMs = 0;
    state.durMs = 0;
    $("room-title").textContent = room.title;
    $("room-sub").textContent = `${providerLabel(room.provider)} · ${room.users || 1} зрителей`;
    renderPlayerEmbed(room.url);
    renderParticipants(room);
    renderChat();
    updateRoomControls();
    switchView("room");
    saveResume(room);
    connectMercury(room);
  }

  function renderParticipants(room) {
    const strip = $("room-participants");
    if (!strip) return;
    const people = [
      { id: state.session?.userId || 0, name: state.session?.name || "Вы", host: true, color: "#3b4c6b" },
      { id: 124689390, name: "Карина", host: false, color: "#5a4973" },
      { id: 201944112, name: "Артём", host: false, color: "#3d5c55" },
      { id: 309811405, name: "Данияр", host: false, color: "#6b434b" },
    ];
    strip.innerHTML = people.map((p) => `
      <button type="button" class="part-pill" data-open-profile="${esc(p.id)}">
        <span class="part-av" style="background:${p.color}">${esc(p.name.charAt(0).toUpperCase())}</span>
        <span>${esc(p.name)}</span>
        ${p.host ? `<span class="part-host" title="Ведущий">★</span>` : ""}
      </button>
    `).join("");
  }

  function updateRoomControls() {
    $("ico-room-play").innerHTML = state.playing
      ? `<rect x="5" y="4" width="3.5" height="12" rx="1"/><rect x="11.5" y="4" width="3.5" height="12" rx="1"/>`
      : `<path d="M6 4.5l10 5.5-10 5.5z" />`;
    $("room-time").textContent = `${fmtTime(state.posMs / 1000)} / ${fmtTime(state.durMs / 1000)}`;
  }

  function renderChat() {
    const log = $("chat-log");
    log.innerHTML = state.chatMessages.map((m) => {
      const rxEntries = Object.entries(m.rx || {});
      return `
      <div class="chat-msg" data-msg-id="${esc(m.id)}">
        <span class="avatar avatar-sm" style="background:${m.color || '#272c3a'}">${esc(String(m.name || "R").charAt(0).toUpperCase())}</span>
        <div class="chat-body">
          <div class="chat-author-row">
            <button type="button" class="chat-author" data-open-profile="${esc(m.uid || "")}">${esc(m.name)}</button>
            <span class="chat-time">${esc(m.time)}</span>
          </div>
          ${m.replyText ? `<div class="chat-quote">${esc(m.replyText)}</div>` : ""}
          <div class="chat-text">${esc(m.text)}</div>
          <div class="chat-rx-row">
            ${rxEntries.map(([em, cnt]) => `<button type="button" class="chat-rx-btn active" data-rx-id="${esc(m.id)}" data-rx-em="${esc(em)}">${em} ${cnt}</button>`).join("")}
            <button type="button" class="chat-rx-btn" data-rx-id="${esc(m.id)}" data-rx-em="👍" title="Нравится">👍</button>
            <button type="button" class="chat-rx-btn" data-reply-id="${esc(m.id)}" title="Ответить">Ответить</button>
          </div>
        </div>
      </div>
    `;
    }).join("");
    log.scrollTop = log.scrollHeight;
  }

  function switchView(name) {
    state.view = name;
    for (const v of ["lobby", "room", "friends", "profile"]) {
      $(`view-${v}`).classList.toggle("hidden", v !== name);
    }
    document.querySelectorAll("[data-nav]").forEach((el) => {
      el.classList.toggle("active", el.dataset.nav === name);
    });
    if (name === "friends") { loadFriends(); renderDmThreads(); }
    if (name === "profile") openProfile(state.session?.userId || 0);
    window.scrollTo({ top: 0 });
  }

  function renderDmThreads() {
    const tBox = $("dm-threads");
    const mBox = $("dm-messages");
    if (!tBox || !mBox) return;
    const threads = Object.values(DEMO_DMS);
    if (!state.activeDmId && threads.length) state.activeDmId = threads[0].id;
    tBox.innerHTML = threads.map((t) => {
      const last = t.messages[t.messages.length - 1];
      return `<button type="button" class="dm-thread-btn${state.activeDmId === t.id ? " active" : ""}" data-dm-id="${esc(t.id)}">
        <span class="avatar avatar-sm" style="background:${t.color}">${esc(t.name.charAt(0))}</span>
        <div class="dm-thread-meta">
          <div class="dm-thread-name">${esc(t.name)}</div>
          <div class="dm-thread-preview">${esc(last ? last.text : "")}</div>
        </div>
      </button>`;
    }).join("");
    const active = DEMO_DMS[state.activeDmId];
    if (active) {
      $("dm-head").textContent = `${active.name} (${active.handle})`;
      mBox.innerHTML = active.messages.map((m) => `
        <div class="dm-bubble${m.own ? " own" : ""}">
          <div>${esc(m.text)}</div>
          <div class="dm-bubble-time">${esc(m.time)}</div>
        </div>
      `).join("");
      mBox.scrollTop = mBox.scrollHeight;
    }
  }

  async function loadFriends() {
    const box = $("friends-panel-list");
    if (state.apiLive && state.session?.token) {
      try {
        const res = await apiFetch("friendships?limit=50");
        const arr = res?.data || res?.friends || [];
        state.friends = arr.map((f) => {
          const u = f?.user || f || {};
          return {
            id: u.id,
            name: u.displayName || u.name || u.handle || `User ${u.id}`,
            handle: u.handle ? `@${String(u.handle).replace(/^@/, "")}` : "",
            avatar: safeUrl(u.displayAvatar || u.avatar || ""),
            online: Boolean(u.isOnline),
            status: u.isOnline ? "В сети" : "Не в сети",
          };
        }).filter((u) => u.id);
      } catch (err) {
        showToast(`Друзья: ${err.message}`);
      }
    }
    const list = state.friends.length ? state.friends : DEMO_FRIENDS;
    const q = ($("friends-search-input")?.value || "").trim().toLowerCase();
    const filtered = list.filter((f) => !q || f.name.toLowerCase().includes(q) || (f.handle || "").toLowerCase().includes(q));
    if (!filtered.length) {
      box.innerHTML = `<div class="empty-state">Никого не найдено.</div>`;
      return;
    }
    box.innerHTML = filtered.map((f) => `
      <div class="friend-row">
        <div class="friend-av-wrap">
          <span class="avatar" style="${f.color ? `background:${f.color}` : ""}">${f.avatar ? `<img src="${esc(f.avatar)}" alt="" />` : esc(f.name.charAt(0).toUpperCase())}</span>
          ${f.online ? `<span class="online-dot" aria-label="В сети"></span>` : ""}
        </div>
        <div class="friend-meta">
          <div class="friend-name">${esc(f.name)}</div>
          <div class="friend-sub">${esc(f.status || f.handle || "Пользователь Rave")}</div>
        </div>
        <div class="friend-actions">
          <button type="button" class="btn-secondary" data-open-dm-name="${esc(f.name)}">Написать</button>
          <button type="button" class="text-btn" data-open-profile="${esc(f.id)}">Профиль</button>
        </div>
      </div>
    `).join("");
  }

  function renderProfileViewModel(vm) {
    const root = $("profile-root");
    const today = new Date();
    today.setHours(0, 0, 0, 0);
    const cells = [];
    for (let i = 125; i >= 0; i -= 1) {
      let lv = "";
      if (vm.dayMap) {
        const dt = new Date(today.getTime() - i * 86400000);
        const val = vm.dayMap.get(`${dt.getFullYear()}-${dt.getMonth()}-${dt.getDate()}`) || 0;
        lv = val <= 0 ? "" : val < 30 ? "lv1" : val < 90 ? "lv2" : val < 180 ? "lv3" : "lv4";
      } else {
        const h = Math.sin((i + 1) * 12.9898) * 43758.5453;
        const r = h - Math.floor(h);
        lv = r < 0.36 ? "" : r < 0.62 ? "lv1" : r < 0.80 ? "lv2" : r < 0.92 ? "lv3" : "lv4";
      }
      cells.push(`<div class="hm-cell ${lv}"></div>`);
    }
    const maxP = vm.providers.length ? Number(vm.providers[0][1]) : 1;
    const vidList = vm.videos?.history || [];
    root.innerHTML = `
      <div class="profile-banner-card">
        <div class="profile-banner"></div>
        <div class="profile-banner-body">
          <div class="profile-head-v3">
            <span class="profile-av-ring">
              <span class="avatar avatar-lg">${vm.avatar ? `<img src="${esc(vm.avatar)}" alt="" />` : esc(vm.name.charAt(0).toUpperCase())}</span>
            </span>
            <button type="button" class="btn-secondary" id="btn-prof-login">${state.session?.token ? "Аккаунт" : "Войти в Rave"}</button>
          </div>
          <div>
            <h1 class="profile-name">${esc(vm.name)}</h1>
            <p class="profile-sub">${esc(vm.handle)}${vm.country ? ` · ${esc(vm.country)}` : ""}${vm.joined ? ` · с ${esc(vm.joined)} г.` : ""}${vm.online ? ` · <span class="status-inline">В сети</span>` : ""}</p>
          </div>
          ${vm.bio ? `<p class="profile-bio">${esc(vm.bio)}</p>` : ""}
        </div>
      </div>
      <div class="stats-row">
        <div class="stat-box"><div class="stat-val">${vm.friends}</div><div class="stat-lbl">Друзей</div></div>
        <div class="stat-box"><div class="stat-val">${fmtMinutes(vm.minutes)}</div><div class="stat-lbl">Просмотрено</div></div>
        <div class="stat-box"><div class="stat-val">${fmtMinutes(vm.longestSession)}</div><div class="stat-lbl">Макс. сессия</div></div>
        <div class="stat-box"><div class="stat-val">${vm.maxHosted}</div><div class="stat-lbl">Пик в комнате</div></div>
      </div>
      <div class="feed-section">
        <h2 class="section-title" style="margin-bottom:12px">Активность</h2>
        <div class="heatmap">${cells.join("")}</div>
      </div>
      ${vm.providers.length ? `<div class="feed-section">
        <h2 class="section-title" style="margin-bottom:12px">Платформы</h2>
        <div class="bar-list">${vm.providers.map(([k, v]) => `<div class="bar-row">
          <span>${esc(k)}</span>
          <div class="bar-track"><div class="bar-fill" style="width:${Math.max(4, Math.round((Number(v) / maxP) * 100))}%"></div></div>
          <span>${fmtMinutes(v)}</span>
        </div>`).join("")}</div>
      </div>` : ""}
      ${vm.genres?.length ? `<div class="feed-section">
        <h2 class="section-title" style="margin-bottom:12px">Любимые жанры</h2>
        <div class="chip-list">${vm.genres.map((g) => `<span class="tonal-chip">${esc(g)}</span>`).join("")}</div>
      </div>` : ""}
      ${vidList.length ? `<div class="feed-section">
        <h2 class="section-title" style="margin-bottom:12px">Недавно смотрел</h2>
        <div class="pv-video-grid">${vidList.map((v) => `<button type="button" class="pv-vid-item" data-launch-url="${esc(v.url)}" data-launch-title="${esc(v.title)}" data-launch-thumb="${esc(v.thumb)}">
          <img class="pv-vid-thumb" src="${esc(v.thumb)}" alt="" loading="lazy" />
          <div>
            <div class="pv-vid-title">${esc(v.title)}</div>
            <div class="pv-vid-sub">${esc(v.prov)}</div>
          </div>
        </button>`).join("")}</div>
      </div>` : ""}
    `;
    $("btn-prof-login")?.addEventListener("click", () => $("sheet-auth").classList.remove("hidden"));
  }

  async function openProfile(uid) {
    const root = $("profile-root");
    if (!uid || !state.apiLive || !state.session?.token) {
      const demo = DEMO_FRIENDS.find((f) => Number(f.id) === Number(uid));
      renderProfileViewModel(demo ? {
        ...DEMO_PROFILE,
        name: demo.name,
        handle: demo.handle,
        online: demo.online,
        bio: demo.status,
      } : DEMO_PROFILE);
      return;
    }
    root.innerHTML = `<div class="empty-state">Загрузка профиля</div>`;
    try {
      const json = await apiFetch(`profiles/${uid}?clientVersion=1`);
      const d = json?.data || json || {};
      const p = d.profile || d;
      const st = d.statistics || {};
      const sv = (x) => (x && typeof x === "object" && "value" in x ? x.value : x);
      const name = p.displayName || p.name || `User ${uid}`;
      const handle = p.handle ? `@${String(p.handle).replace(/^@/, "")}` : `ID ${uid}`;
      const av = safeUrl(p.displayAvatar || p.avatar || "");
      const bio = typeof d.bio === "string" ? d.bio : (d.bio?.text || d.bio?.bio || "");
      const days = Array.isArray(st.raveTimeCharts?.days) ? st.raveTimeCharts.days : [];
      const dayMap = new Map(days.map((x) => {
        const dt = new Date(Number(x.date));
        return [`${dt.getFullYear()}-${dt.getMonth()}-${dt.getDate()}`, Number(x.value) || 0];
      }));
      const today = new Date();
      today.setHours(0, 0, 0, 0);
      const cells = [];
      for (let i = 125; i >= 0; i -= 1) {
        const dt = new Date(today.getTime() - i * 86400000);
        const val = dayMap.get(`${dt.getFullYear()}-${dt.getMonth()}-${dt.getDate()}`) || 0;
        const lv = val <= 0 ? "" : val < 30 ? "lv1" : val < 90 ? "lv2" : val < 180 ? "lv3" : "lv4";
        cells.push(`<div class="hm-cell ${lv}"></div>`);
      }
      const provSlices = d.categoriesAndProviders?.providers?.slices || {};
      const provEntries = Object.entries(provSlices)
        .filter(([k, v]) => Number(v) > 0 && !/^(PORNHUB|XVIDEOS|XHAMSTER|REDTUBE|XNXX)$/i.test(k))
        .sort((a, b) => Number(b[1]) - Number(a[1]))
        .slice(0, 5);
      const maxP = provEntries.length ? Number(provEntries[0][1]) : 1;

      root.innerHTML = `
        <div class="profile-head">
          <span class="avatar avatar-lg">${av ? `<img src="${esc(av)}" alt="" />` : esc(name.charAt(0).toUpperCase())}</span>
          <div>
            <h1 class="profile-name">${esc(name)}</h1>
            <p class="profile-sub">${esc(handle)}</p>
          </div>
        </div>
        ${bio ? `<p class="profile-bio">${esc(bio)}</p>` : ""}
        <div class="stats-row">
          <div class="stat-box"><div class="stat-val">${sv(st.friends) ?? 0}</div><div class="stat-lbl">Друзей</div></div>
          <div class="stat-box"><div class="stat-val">${fmtMinutes(sv(st.raveTime) || 0)}</div><div class="stat-lbl">Просмотрено</div></div>
          <div class="stat-box"><div class="stat-val">${fmtMinutes(sv(st.longestSession) || 0)}</div><div class="stat-lbl">Макс. сессия</div></div>
          <div class="stat-box"><div class="stat-val">${sv(st.largestHostedRave) ?? 0}</div><div class="stat-lbl">Пик в комнате</div></div>
        </div>
        <div class="feed-section">
          <h2 class="section-title" style="margin-bottom:10px">Активность</h2>
          <div class="heatmap">${cells.join("")}</div>
        </div>
        ${provEntries.length ? `<div class="feed-section">
          <h2 class="section-title" style="margin-bottom:10px">Платформы</h2>
          <div class="bar-list">${provEntries.map(([k, v]) => `<div class="bar-row">
            <span>${esc(k)}</span>
            <div class="bar-track"><div class="bar-fill" style="width:${Math.max(4, Math.round((Number(v) / maxP) * 100))}%"></div></div>
            <span>${fmtMinutes(v)}</span>
          </div>`).join("")}</div>
        </div>` : ""}
      `;
    } catch (err) {
      root.innerHTML = `<div class="empty-state">Ошибка загрузки профиля: ${esc(err.message)}</div>`;
    }
  }

  async function searchYouTube(q) {
    const box = $("yt-results");
    if (q.trim().length < 2) {
      box.innerHTML = "";
      return;
    }
    box.innerHTML = `<div class="empty-state">Поиск видео</div>`;
    try {
      const resp = await fetch(`/api/yt-search?q=${encodeURIComponent(q.trim())}`);
      if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
      const data = await resp.json();
      const items = data.items || [];
      if (!items.length) {
        box.innerHTML = `<div class="empty-state">Ничего не найдено.</div>`;
        return;
      }
      box.innerHTML = items.map((it) => `
        <button type="button" class="yt-row" data-launch-url="${esc(it.url)}" data-launch-title="${esc(it.title)}" data-launch-thumb="${esc(it.thumb)}">
          <img src="${esc(it.thumb)}" alt="" loading="lazy" />
          <div>
            <div class="yt-row-title">${esc(it.title)}</div>
            <div class="yt-row-sub">${esc(it.channel)}${it.duration ? ` · ${esc(it.duration)}` : ""}</div>
          </div>
        </button>
      `).join("");
    } catch {
      box.innerHTML = `<div class="empty-state">Поиск YouTube доступен после подключения Cloudflare Worker.</div>`;
    }
  }

  // Events
  window.addEventListener("scroll", () => {
    $("app-header").classList.toggle("scrolled", window.scrollY > 8);
  }, { passive: true });

  document.addEventListener("click", (e) => {
    const navEl = e.target.closest("[data-nav]");
    if (navEl) {
      e.preventDefault();
      switchView(navEl.dataset.nav);
      return;
    }
    const roomBtn = e.target.closest("[data-room-id]");
    if (roomBtn) {
      const found = state.rooms.find((r) => r.id === roomBtn.dataset.roomId);
      if (found) openRoom(found);
      return;
    }
    const resumeBtn = e.target.closest("[data-resume-url]");
    if (resumeBtn) {
      openRoom({
        id: `local-${Date.now()}`,
        title: resumeBtn.dataset.resumeTitle || "Видео",
        provider: detectProvider(resumeBtn.dataset.resumeUrl),
        url: resumeBtn.dataset.resumeUrl,
        users: 1,
      });
      return;
    }
    const launchBtn = e.target.closest("[data-launch-url]");
    if (launchBtn) {
      $("sheet-create").classList.add("hidden");
      openRoom({
        id: `web-${Date.now()}`,
        title: launchBtn.dataset.launchTitle || "Новая комната",
        provider: detectProvider(launchBtn.dataset.launchUrl),
        url: launchBtn.dataset.launchUrl,
        thumb: launchBtn.dataset.launchThumb || "",
        users: 1,
      });
      return;
    }
    const profBtn = e.target.closest("[data-open-profile]");
    if (profBtn && profBtn.dataset.openProfile) {
      switchView("profile");
      openProfile(Number(profBtn.dataset.openProfile));
    }
  });

  $("source-tabs").addEventListener("click", (e) => {
    const tab = e.target.closest("[data-source]");
    if (!tab) return;
    state.source = tab.dataset.source;
    $("source-tabs").querySelectorAll(".brand-tab").forEach((b) => {
      const on = b === tab;
      b.classList.toggle("active", on);
      b.setAttribute("aria-selected", on ? "true" : "false");
    });
    renderLobby();
  });

  $("friends-tabs").addEventListener("click", (e) => {
    const tab = e.target.closest("[data-ftab]");
    if (!tab) return;
    const isDm = tab.dataset.ftab === "dm";
    $("friends-tabs").querySelectorAll(".seg-tab").forEach((b) => {
      const on = b === tab;
      b.classList.toggle("active", on);
      b.setAttribute("aria-selected", on ? "true" : "false");
    });
    $("friends-panel-list").classList.toggle("hidden", isDm);
    document.querySelector(".friends-search")?.classList.toggle("hidden", isDm);
    $("friends-panel-dm").classList.toggle("hidden", !isDm);
  });

  $("lobby-search").addEventListener("input", (e) => {
    state.query = e.target.value;
    renderLobby();
  });
  $("lobby-search").addEventListener("keydown", (e) => {
    if (e.key === "Enter" && /^https?:\/\//i.test(state.query.trim())) {
      const url = state.query.trim();
      openRoom({ id: `url-${Date.now()}`, title: "Комната по ссылке", provider: detectProvider(url), url, users: 1 });
    }
  });

  $("btn-refresh-rooms").addEventListener("click", loadRooms);
  $("btn-open-create").addEventListener("click", () => $("sheet-create").classList.remove("hidden"));
  $("bnav-create").addEventListener("click", () => $("sheet-create").classList.remove("hidden"));
  $("btn-close-create").addEventListener("click", () => $("sheet-create").classList.add("hidden"));
  $("sheet-create").addEventListener("click", (e) => {
    if (e.target === $("sheet-create")) $("sheet-create").classList.add("hidden");
  });

  $("btn-header-avatar").addEventListener("click", () => {
    $("btn-auth-logout").classList.toggle("hidden", !state.session?.token);
    $("sheet-auth").classList.remove("hidden");
  });
  $("btn-close-auth").addEventListener("click", () => $("sheet-auth").classList.add("hidden"));
  $("sheet-auth").addEventListener("click", (e) => {
    if (e.target === $("sheet-auth")) $("sheet-auth").classList.add("hidden");
  });

  $("auth-token-form").addEventListener("submit", (e) => {
    e.preventDefault();
    const token = $("auth-token-input").value.trim().replace(/^r:/i, "");
    const uid = Number($("auth-uid-input").value.trim()) || 0;
    if (!token) return;
    saveSession({
      token,
      userId: uid,
      name: uid ? `ID ${uid}` : "Rave",
      ssaid: crypto.randomUUID ? crypto.randomUUID().replace(/-/g, "") : String(Date.now()),
    });
    $("sheet-auth").classList.add("hidden");
    showToast("Сессия сохранена на устройстве");
    loadRooms();
  });
  $("btn-auth-logout").addEventListener("click", () => {
    saveSession(null);
    $("sheet-auth").classList.add("hidden");
    showToast("Вы вышли из аккаунта");
    loadRooms();
  });

  $("create-url-form").addEventListener("submit", (e) => {
    e.preventDefault();
    const url = safeUrl($("create-url-input").value);
    if (!url) { showToast("Введите корректную ссылку http/https"); return; }
    $("sheet-create").classList.add("hidden");
    $("create-url-input").value = "";
    openRoom({ id: `url-${Date.now()}`, title: "Новая комната", provider: detectProvider(url), url, users: 1 });
  });
  $("create-search-form").addEventListener("submit", (e) => {
    e.preventDefault();
    searchYouTube($("create-search-input").value);
  });

  $("btn-leave-room").addEventListener("click", () => {
    if (state.ws) { try { state.ws.close(); } catch { /* ignore */ } state.ws = null; }
    $("player-stage").innerHTML = "";
    state.activeRoom = null;
    switchView("lobby");
  });
  $("btn-room-share").addEventListener("click", async () => {
    const text = state.activeRoom?.url || location.href;
    try {
      await navigator.clipboard.writeText(text);
      showToast("Ссылка скопирована");
    } catch {
      showToast(text);
    }
  });
  $("btn-tap-play").addEventListener("click", () => {
    $("btn-tap-play").classList.add("hidden");
    state.playing = true;
    postPlayerCommand(true);
    updateRoomControls();
  });
  $("btn-room-play").addEventListener("click", () => {
    state.playing = !state.playing;
    postPlayerCommand(state.playing);
    updateRoomControls();
  });
  $("btn-room-sync").addEventListener("click", () => {
    postPlayerCommand(state.playing, Math.floor(state.posMs / 1000));
    showToast("Плеер синхронизирован");
  });

  $("btn-room-mute")?.addEventListener("click", () => {
    state.muted = !state.muted;
    const vid = $("player-stage")?.querySelector("video");
    if (vid) vid.muted = state.muted;
    $("btn-room-mute").style.opacity = state.muted ? "0.45" : "1";
    showToast(state.muted ? "Звук выключен" : "Звук включён");
  });
  $("btn-room-fs")?.addEventListener("click", () => {
    const el = document.querySelector(".stage-wrap");
    if (!el) return;
    if (document.fullscreenElement) document.exitFullscreen?.().catch(() => {});
    else el.requestFullscreen?.().catch(() => {});
  });
  $("chat-log")?.addEventListener("click", (e) => {
    const rxBtn = e.target.closest("[data-rx-id]");
    if (rxBtn) {
      const msg = state.chatMessages.find((m) => m.id === rxBtn.dataset.rxId);
      if (msg) {
        msg.rx = msg.rx || {};
        const em = rxBtn.dataset.rxEm;
        msg.rx[em] = (msg.rx[em] || 0) + 1;
        renderChat();
      }
      return;
    }
    const rpBtn = e.target.closest("[data-reply-id]");
    if (rpBtn) {
      const msg = state.chatMessages.find((m) => m.id === rpBtn.dataset.replyId);
      if (msg) {
        state.replyTarget = `${msg.name}: ${msg.text.slice(0, 60)}`;
        $("reply-bar-text").textContent = state.replyTarget;
        $("reply-bar").classList.remove("hidden");
        $("chat-input")?.focus();
      }
    }
  });
  $("btn-reply-clear")?.addEventListener("click", () => {
    state.replyTarget = null;
    $("reply-bar")?.classList.add("hidden");
  });
  $("friends-search-input")?.addEventListener("input", loadFriends);
  document.addEventListener("click", (e) => {
    const dmBtn = e.target.closest("[data-dm-id]");
    if (dmBtn) {
      state.activeDmId = dmBtn.dataset.dmId;
      renderDmThreads();
      return;
    }
    const openDm = e.target.closest("[data-open-dm-name]");
    if (openDm) {
      const targetName = openDm.dataset.openDmName;
      const found = Object.values(DEMO_DMS).find((t) => t.name === targetName);
      if (found) state.activeDmId = found.id;
      $("friends-tabs").querySelector('[data-ftab="dm"]')?.click();
      renderDmThreads();
    }
  });
  $("dm-form")?.addEventListener("submit", (e) => {
    e.preventDefault();
    const inp = $("dm-input");
    const txt = inp?.value.trim() || "";
    if (!txt || !state.activeDmId) return;
    inp.value = "";
    const active = DEMO_DMS[state.activeDmId];
    if (active) {
      active.messages.push({
        own: true,
        text: txt,
        time: new Date().toLocaleTimeString("ru-RU", { hour: "2-digit", minute: "2-digit" }),
      });
      renderDmThreads();
    }
  });

  $("chat-form").addEventListener("submit", (e) => {
    e.preventDefault();
    const txt = $("chat-input").value.trim();
    if (!txt) return;
    $("chat-input").value = "";
    const replyText = state.replyTarget || "";
    state.replyTarget = null;
    $("reply-bar")?.classList.add("hidden");
    state.chatMessages.push({
      id: `local-${Date.now()}`,
      uid: state.session?.userId || 0,
      name: state.session?.name || "Вы",
      color: "#3b4c6b",
      text: txt,
      replyText,
      time: new Date().toLocaleTimeString("ru-RU", { hour: "2-digit", minute: "2-digit" }),
      rx: {},
    });
    renderChat();
    if (state.ws && state.ws.readyState === WebSocket.OPEN) {
      try {
        state.ws.send(JSON.stringify({ request: true, id: state.wsSeq++, method: "say", data: { text: txt } }));
      } catch { /* ignore */ }
    }
  });

  // Boot
  seedDemoContinue();
  updateHeaderAvatar();
  checkEdgeHealth().then(() => loadRooms());
})();
