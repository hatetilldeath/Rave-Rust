(() => {
  "use strict";

  const $ = (id) => document.getElementById(id);
  const STORAGE_SESSION = "rave_web_session";
  const STORAGE_RESUME = "rave_web_resume";
  const AVATARS = ["/avatars/av1.jpg", "/avatars/av2.jpg", "/avatars/av3.jpg", "/avatars/av4.jpg"];

  const state = {
    view: "lobby",
    source: "all",
    query: "",
    apiLive: false,
    session: loadSession(),
    rooms: [],
    heroItems: [],
    heroIndex: 0,
    heroTimer: 0,
    heroFront: 0,
    heroRoom: null,
    activeRoom: null,
    ws: null,
    wsSeq: 1,
    playing: false,
    muted: false,
    posMs: 0,
    durMs: 0,
    chatMessages: [],
    replyTarget: null,
    friends: [],
    activeDmId: "dm-1",
  };

  try {
    const tg = window.Telegram && window.Telegram.WebApp;
    if (tg) {
      tg.ready();
      tg.expand();
      if (typeof tg.setHeaderColor === "function") tg.setHeaderColor("#000000");
      if (typeof tg.setBackgroundColor === "function") tg.setBackgroundColor("#000000");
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
    toastTimer = setTimeout(() => el.classList.add("hidden"), 2500);
  }

  function loadSession() {
    try {
      const raw = localStorage.getItem(STORAGE_SESSION);
      return raw ? JSON.parse(raw) : null;
    } catch { return null; }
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
    const hasSess = Boolean(state.session?.token);
    $("btn-header-signin")?.classList.toggle("hidden", hasSess);
    $("btn-header-avatar")?.classList.toggle("hidden", !hasSess);
    const box = $("header-avatar-inner");
    if (!box) return;
    const av = safeUrl(state.session?.avatar || "/avatars/av2.jpg");
    box.innerHTML = `<img src="${esc(av)}" alt="" />`;
  }

  function parseYouTubeId(raw) {
    const s = safeUrl(raw);
    if (!s || s.startsWith("/")) return null;
    try {
      const u = new URL(s);
      if (u.hostname === "youtu.be") {
        const id = u.pathname.replace(/^\/+/, "").split("/")[0];
        return /^[a-zA-Z0-9_-]{11}$/.test(id) ? id : null;
      }
      if (u.hostname === "youtube.com" || u.hostname.endsWith(".youtube.com")) {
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
    if (!s || s.startsWith("/")) return null;
    try {
      const u = new URL(s);
      const h = u.hostname.toLowerCase();
      if (!(h === "vkvideo.ru" || h.endsWith(".vkvideo.ru") || h === "vk.com" || h.endsWith(".vk.com") || h === "vk.ru" || h.endsWith(".vk.ru"))) return null;
      const m = `${u.searchParams.get("z") || ""} ${u.pathname}`.match(/video(-?\d+)_(\d+)/);
      return m ? `https://vkvideo.ru/video_ext.php?oid=${m[1]}&id=${m[2]}&hd=2` : null;
    } catch { return null; }
  }

  function parseRutubeEmbed(raw) {
    const s = safeUrl(raw);
    if (!s || s.startsWith("/")) return null;
    try {
      const u = new URL(s);
      const h = u.hostname.toLowerCase();
      if (!(h === "rutube.ru" || h.endsWith(".rutube.ru"))) return null;
      const m = u.pathname.match(/\/(?:video|shorts|play\/embed)\/([a-zA-Z0-9_-]{10,48})/);
      return m ? `https://rutube.ru/play/embed/${m[1]}/` : null;
    } catch { return null; }
  }

  function parseVimeoEmbed(raw) {
    const s = safeUrl(raw);
    if (!s || s.startsWith("/")) return null;
    try {
      const u = new URL(s);
      const h = u.hostname.toLowerCase();
      if (!(h === "vimeo.com" || h.endsWith(".vimeo.com"))) return null;
      const m = u.pathname.match(/\/(\d{5,14})/);
      return m ? `https://player.vimeo.com/video/${m[1]}` : null;
    } catch { return null; }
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
      youtube: "YouTube", vk: "VK Видео", rutube: "Rutube", twitch: "Twitch",
      soundcloud: "SoundCloud", crunchyroll: "Crunchyroll", netflix: "Netflix",
      prime: "Prime Video", vimeo: "Vimeo", web: "Веб",
    };
    return map[String(p || "").toLowerCase()] || "Видео";
  }

  const DEMO_ROOMS = [
    {
      id: "demo-1",
      title: "Интерстеллар",
      desc: "Разбор сцен и научные детали в открытой комнате YouTube. Можно присоединиться прямо сейчас.",
      provider: "youtube",
      url: "https://www.youtube.com/watch?v=aqz-KE-bpKQ",
      thumb: "/posters/scifi.jpg",
      users: 14,
      avs: [AVATARS[0], AVATARS[1], AVATARS[2], AVATARS[3]],
    },
    {
      id: "demo-2",
      title: "Стендап вечер: лучшие выпуски",
      provider: "vk",
      url: "https://vkvideo.ru/",
      thumb: "/posters/show.jpg",
      users: 23,
      avs: [AVATARS[2], AVATARS[0], AVATARS[3]],
    },
    {
      id: "demo-3",
      title: "Ночная акустика в лофте",
      provider: "soundcloud",
      url: "https://soundcloud.com/forss/flickermood",
      thumb: "/posters/acoustic.jpg",
      users: 8,
      avs: [AVATARS[3], AVATARS[1]],
    },
    {
      id: "demo-4",
      title: "Космос и телескопы (4K)",
      provider: "rutube",
      url: "https://rutube.ru/",
      thumb: "/posters/cosmos.jpg",
      users: 6,
      avs: [AVATARS[1], AVATARS[3]],
    },
    {
      id: "demo-5",
      title: "Гранд-финал: главная сцена",
      provider: "twitch",
      url: "https://www.twitch.tv/",
      thumb: "/posters/esports.jpg",
      users: 19,
      avs: [AVATARS[0], AVATARS[2], AVATARS[1]],
    },
    {
      id: "demo-6",
      title: "Летняя станция у моря",
      provider: "crunchyroll",
      url: "https://www.youtube.com/watch?v=YE7VzlLtp-4",
      thumb: "/posters/anime.jpg",
      users: 11,
      avs: [AVATARS[3], AVATARS[0], AVATARS[2]],
    },
  ];

  const DEMO_FRIENDS = [
    { id: 124689390, name: "Карина", handle: "@karinkkkkk", avatar: AVATARS[0], online: true, status: "Смотрит: Интерстеллар" },
    { id: 201944112, name: "Артём", handle: "@artem_cinema", avatar: AVATARS[1], online: true, status: "В сети" },
    { id: 309811405, name: "Данияр", handle: "@dan_kz", avatar: AVATARS[2], online: false, status: "Был 40 мин назад" },
    { id: 412055821, name: "София", handle: "@sofia_vibes", avatar: AVATARS[3], online: true, status: "Слушает SoundCloud" },
  ];

  const DEMO_DMS = {
    "dm-1": {
      id: "dm-1", name: "Карина", handle: "@karinkkkkk", avatar: AVATARS[0],
      messages: [
        { own: false, text: "Зайдёшь сегодня на вечерний кинопоказ?", time: "21:14" },
        { own: true, text: "Да, через 10 минут запущу комнату!", time: "21:16" },
        { own: false, text: "Огонь, закинь ссылку сюда как создашь", time: "21:17" },
      ],
    },
    "dm-2": {
      id: "dm-2", name: "Артём", handle: "@artem_cinema", avatar: AVATARS[1],
      messages: [
        { own: false, text: "Посмотри повтор гранд-финала, там крутой камбэк", time: "19:42" },
        { own: true, text: "Окей, добавил в историю", time: "19:50" },
      ],
    },
  };

  const DEMO_PROFILE = {
    name: "Кирилл", handle: "@qwezz_ezz", country: "KZ", joined: "2023", online: true,
    avatar: AVATARS[1],
    bio: "Вечерние кинопоказы, документалки о космосе и хорошая музыка с друзьями.",
    friends: 12, minutes: 16188, longestSession: 2039, maxHosted: 14,
    providers: [["VK Видео", 7392], ["YouTube", 4519], ["Rutube", 1240], ["SoundCloud", 890], ["Twitch", 412]],
    genres: ["Анимация", "Фантастика", "Комедия", "Боевик", "Драма", "Документальное"],
    videos: [
      { title: "Интерстеллар", prov: "YouTube", thumb: "/posters/scifi.jpg", url: "https://www.youtube.com/watch?v=aqz-KE-bpKQ" },
      { title: "Ночная акустика в лофте", prov: "SoundCloud", thumb: "/posters/acoustic.jpg", url: "https://soundcloud.com/forss/flickermood" },
      { title: "Стендап вечер", prov: "VK Видео", thumb: "/posters/show.jpg", url: "https://vkvideo.ru/" },
      { title: "Космос и телескопы", prov: "Rutube", thumb: "/posters/cosmos.jpg", url: "https://rutube.ru/" },
    ],
  };

  async function apiFetch(path, opts = {}) {
    const headers = { "Content-Type": "application/json", ...(opts.headers || {}) };
    if (state.session?.token) headers.Authorization = `bearer ${state.session.token}`;
    if (state.session?.ssaid) headers["X-Rave-SSAID"] = state.session.ssaid;
    const resp = await fetch(`/api/rave/${path}`, { ...opts, headers });
    const text = await resp.text();
    let json = null;
    try { json = JSON.parse(text); } catch { /* noop */ }
    if (!resp.ok) throw new Error(json?.error?.message || json?.error || `HTTP ${resp.status}`);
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

  function pickThumb(m) {
    for (const k of ["videoThumbnail", "video_thumbnail", "thumbnail", "thumb", "poster", "image", "preview", "thumbnailUrl"]) {
      const u = safeUrl(m[k]);
      if (u) return u;
    }
    for (const f of ["thumbnails", "videoThumbnails", "images"]) {
      const obj = m[f];
      if (!obj) continue;
      if (Array.isArray(obj)) {
        for (let i = obj.length - 1; i >= 0; i -= 1) {
          const it = obj[i];
          const u = safeUrl(typeof it === "string" ? it : it?.url);
          if (u) return u;
        }
      } else if (typeof obj === "object") {
        for (const k of ["maxres", "high", "medium", "standard", "default", "large", "small", "url"]) {
          const v = obj[k];
          const u = safeUrl(typeof v === "string" ? v : v?.url);
          if (u) return u;
        }
      }
    }
    return "";
  }

  function pickAvatar(u) {
    if (!u || typeof u !== "object") return "";
    for (const k of ["displayAvatar", "display_avatar"]) {
      const s = safeUrl(u[k]);
      if (s) return s;
    }
    if (u.avatars && typeof u.avatars === "object") {
      for (const k of ["large", "medium", "small", "original", "default"]) {
        const s = safeUrl(u.avatars[k]);
        if (s) return s;
      }
    }
    for (const k of ["avatar", "photo", "picture"]) {
      const s = safeUrl(u[k]);
      if (s) return s;
    }
    return "";
  }

  function normalizeMeshList(payload) {
    const arr = Array.isArray(payload?.data) ? payload.data
      : Array.isArray(payload?.meshes) ? payload.meshes
        : Array.isArray(payload) ? payload : [];
    return arr.map((item, idx) => {
      const m = item?.mesh || item || {};
      const usersArr = Array.isArray(item?.users) ? item.users : (Array.isArray(m.users) ? m.users : []);
      const participants = usersArr.map((u) => ({
        id: Number(u.user_id || u.id || 0),
        name: u.name || u.displayName || u.display_name || (u.handle ? `@${String(u.handle).replace(/^@/, "")}` : "Участник"),
        avatar: pickAvatar(u) || AVATARS[idx % 4],
        host: Boolean(u.is_leader || u.isLeader || (m.originator && Number(u.user_id || u.id) === Number(m.originator))),
      }));
      const avs = usersArr.map(pickAvatar).filter(Boolean).slice(0, 4);
      const url = safeUrl(m.videoUrl || m.video_url || m.url || m.mediaUrl || m.media_url || "");
      const thumb = pickThumb(m) || `/posters/${["scifi","show","acoustic","cosmos","esports","anime"][idx % 6]}.jpg`;
      return {
        id: String(m.id || m.meshId || ""),
        title: m.videoTitle || m.video_title || m.title || "Комната Rave",
        provider: String(m.videoProvider || m.video_provider || detectProvider(url)).toLowerCase(),
        url,
        thumb,
        users: participants.length || Number(m.usersCount || m.numUsers || 0) || 1,
        avs: avs.length ? avs : [AVATARS[idx % 4], AVATARS[(idx + 1) % 4]],
        participants,
        server: m.server || "",
      };
    }).filter((r) => r.id);
  }

  function setModeNotice(text, isError = false, showRetry = false) {
    const bar = $("mode-notice");
    const span = $("mode-notice-text");
    const retry = $("btn-retry-rooms");
    if (!bar || !span) return;
    if (!text) { bar.classList.add("hidden"); return; }
    span.textContent = text;
    bar.classList.toggle("is-error", isError);
    bar.classList.remove("hidden");
    retry?.classList.toggle("hidden", !showRetry);
  }

  function renderLobbySkeleton() {
    const feed = $("room-grid");
    if (!feed) return;
    feed.innerHTML = `<div class="feed-row-asym"><div class="skel-card"></div><div class="skel-card"></div></div><div class="feed-row-3"><div class="skel-card"></div><div class="skel-card"></div><div class="skel-card"></div></div>`;
  }

  async function loadRooms() {
    const refBtn = $("btn-refresh-rooms");
    if (state.apiLive && state.session?.token) {
      setModeNotice("");
      refBtn?.classList.add("spinning");
      if (!state.rooms.length || state.rooms[0]?.id?.startsWith("demo-")) renderLobbySkeleton();
      const dev = encodeURIComponent(state.session.deviceId || getOrCreateDeviceId());
      const mkPath = (kind, lim, lang = "en") =>
        `meshes/self?deviceId=${dev}&public=${kind === "public"}&friends=${kind === "friends"}&local=${kind === "local"}&invited=${kind === "invited"}&limit=${lim}&lang=${lang}`;
      try {
        const results = await Promise.allSettled([
          apiFetch(mkPath("invited", 12)),
          apiFetch(mkPath("friends", 12)),
          apiFetch(mkPath("public", 24, "en")),
        ]);
        const seen = new Set();
        const merged = [];
        const errs = [];
        for (const res of results) {
          if (res.status === "fulfilled") {
            for (const r of normalizeMeshList(res.value)) {
              if (!seen.has(r.id)) {
                seen.add(r.id);
                merged.push(r);
              }
            }
          } else {
            errs.push(res.reason?.message || "err");
          }
        }
        if (!merged.length) {
          try {
            const ruRes = await apiFetch(mkPath("public", 24, "ru"));
            for (const r of normalizeMeshList(ruRes)) {
              if (!seen.has(r.id)) {
                seen.add(r.id);
                merged.push(r);
              }
            }
          } catch { /* ignore fallback err */ }
        }
        refBtn?.classList.remove("spinning");
        if (merged.length) {
          state.rooms = merged;
          renderLobby();
          setModeNotice(`В эфире: ${merged.length} комнат`);
          return;
        }
        state.rooms = [];
        renderLobby();
        if (errs.length === results.length) {
          setModeNotice(`Не удалось загрузить живые комнаты: ${errs[0]}`, true, true);
        } else {
          setModeNotice("Активных комнат сейчас нет. Создайте первую!", false, true);
        }
        return;
      } catch (err) {
        refBtn?.classList.remove("spinning");
        state.rooms = [];
        renderLobby();
        setModeNotice(`Не удалось загрузить живые комнаты: ${err.message}`, true, true);
        return;
      }
    } else if (state.apiLive) {
      setModeNotice("Демо-режим. Войдите в аккаунт Rave, чтобы видеть живые комнаты и друзей.");
    } else {
      setModeNotice("Локальный предпросмотр.");
    }
    state.rooms = DEMO_ROOMS;
    renderLobby();
  }

  const prefersReducedMotion = () => {
    try { return window.matchMedia("(prefers-reduced-motion: reduce)").matches; } catch { return false; }
  };

  function renderHeroDots() {
    const dots = $("hero-dots");
    if (!dots) return;
    if (state.heroItems.length <= 1) { dots.innerHTML = ""; return; }
    dots.innerHTML = state.heroItems.map((item, i) => `
      <button type="button" role="tab" aria-selected="${i === state.heroIndex ? "true" : "false"}"
        aria-label="${esc(item.title)}" class="hero-dot${i === state.heroIndex ? " active" : ""}" data-hero-idx="${i}">
        <span class="hero-dot-fill"></span>
      </button>
    `).join("");
  }

  function stopHeroTimer() {
    if (state.heroTimer) { clearInterval(state.heroTimer); state.heroTimer = 0; }
  }

  function startHeroTimer() {
    stopHeroTimer();
    if (state.heroItems.length <= 1 || state.view !== "lobby" || prefersReducedMotion()) return;
    state.heroTimer = setInterval(() => {
      if (state.view !== "lobby" || document.hidden) return;
      const next = (state.heroIndex + 1) % state.heroItems.length;
      setHeroIndex(next, true);
    }, 7000);
  }

  function setHeroIndex(idx, animate = false) {
    const room = state.heroItems[idx];
    if (!room) return;
    const changed = state.heroRoom && state.heroRoom.id !== room.id;
    state.heroIndex = idx;
    renderHero(room, animate && changed);
    renderHeroDots();
    startHeroTimer();
  }

  function renderHero(room, animate = false) {
    if (!room) return;
    state.heroRoom = room;
    const nextUrl = safeUrl(room.thumb) || "/posters/scifi.jpg";
    const hero = $("cinema-hero");
    const current = $("hero-img");
    if (animate && hero && current && current.getAttribute("src") !== nextUrl) {
      const ghost = current.cloneNode(false);
      ghost.removeAttribute("id");
      ghost.classList.remove("is-active");
      ghost.setAttribute("aria-hidden", "true");
      ghost.style.opacity = "1";
      hero.insertBefore(ghost, current.nextSibling);
      current.src = nextUrl;
      current.classList.remove("is-active");
      void current.offsetWidth;
      current.classList.add("is-active");
      requestAnimationFrame(() => { ghost.style.opacity = "0"; });
      setTimeout(() => ghost.remove(), 800);
    } else if (current) {
      current.src = nextUrl;
      current.classList.add("is-active");
    }
    const content = $("hero-content");
    if (animate && content) {
      content.classList.remove("is-entering");
      void content.offsetWidth;
      content.classList.add("is-entering");
    }
    $("hero-title").textContent = room.title;
    $("hero-sub").textContent = room.desc || `${providerLabel(room.provider)}. Открытая комната, можно присоединиться прямо сейчас.`;
    const avs = (room.avs || AVATARS).slice(0, 4);
    $("hero-viewers").innerHTML = `${avs.map((a) => `<img src="${esc(safeUrl(a))}" alt="" />`).join("")}<span>${room.users} зрителей</span>`;
  }

  function renderCard(r, idx = 0) {
    const avs = (r.avs || AVATARS).slice(0, 3);
    return `<button type="button" class="poster-card" style="--i:${idx}" data-room-id="${esc(r.id)}">
      <div class="poster-frame">
        <img src="${esc(safeUrl(r.thumb) || "/posters/scifi.jpg")}" alt="" loading="lazy" />
        <span class="poster-play" aria-hidden="true"><svg viewBox="0 0 24 24" fill="currentColor"><path d="M8 5.5v13l11-6.5z"/></svg></span>
      </div>
      <div class="poster-meta">
        <div class="poster-text">
          <div class="poster-title">${esc(r.title)}</div>
          <div class="poster-sub-row">
            <span class="poster-sub">${esc(providerLabel(r.provider))} · ${r.users} зрителей</span>
            <div class="p-avs p-avs-mob">${avs.map((a) => `<img src="${esc(safeUrl(a))}" alt="" />`).join("")}</div>
          </div>
        </div>
        <div class="p-avs p-avs-desk">${avs.map((a) => `<img src="${esc(safeUrl(a))}" alt="" />`).join("")}</div>
      </div>
    </button>`;
  }

  function renderContinue() {
    let map = {};
    try { map = JSON.parse(localStorage.getItem(STORAGE_RESUME) || "{}"); } catch { /* noop */ }
    const entries = Object.values(map).filter((x) => x && x.url && x.title).sort((a, b) => (b.at || 0) - (a.at || 0)).slice(0, 4);
    const sec = $("continue-section");
    const grid = $("continue-grid");
    if (!entries.length) { sec.classList.add("hidden"); return; }
    sec.classList.remove("hidden");
    grid.innerHTML = entries.map((e) => {
      const pct = e.durMs > 0 ? Math.min(100, Math.round((e.posMs / e.durMs) * 100)) : 0;
      const thumb = safeUrl(e.thumb || "/posters/scifi.jpg");
      return `<button type="button" class="continue-item" data-resume-url="${esc(e.url)}" data-resume-title="${esc(e.title)}">
        <div class="continue-thumb-wrap">
          <img class="continue-thumb" src="${esc(thumb)}" alt="" loading="lazy" />
          <div class="progress-track"><div class="progress-fill" style="width:${pct}%"></div></div>
        </div>
        <div class="continue-meta">
          <div class="continue-title">${esc(e.title)}</div>
          <div class="continue-sub">${esc(fmtTime((e.posMs || 0) / 1000))}</div>
        </div>
      </button>`;
    }).join("");
  }

  function renderLobby() {
    renderContinue();
    const q = state.query.trim().toLowerCase();
    const src = state.source;
    const filtered = state.rooms.filter((r) => {
      if (src !== "all" && !r.provider.includes(src)) return false;
      if (q && !r.title.toLowerCase().includes(q) && !r.provider.toLowerCase().includes(q)) return false;
      return true;
    });

    const feed = $("room-grid");
    if (!filtered.length) {
      feed.innerHTML = `<div class="empty-state">По этому фильтру комнат пока нет.</div>`;
      return;
    }

    state.heroItems = filtered.slice(0, Math.min(4, filtered.length));
    state.heroIndex = 0;
    renderHero(state.heroItems[0], false);
    renderHeroDots();
    startHeroTimer();

    const rest = filtered.slice(1);
    if (!rest.length) {
      feed.innerHTML = "";
      return;
    }
    const html = [];
    if (rest.length >= 2) {
      html.push(`<div class="feed-row-asym">${renderCard(rest[0], 0)}${renderCard(rest[1], 1)}</div>`);
      const tail = rest.slice(2);
      if (tail.length) {
        html.push(`<div class="feed-row-3">${tail.map((r, i) => renderCard(r, i + 2)).join("")}</div>`);
      }
    } else {
      html.push(`<div class="feed-row-3">${rest.map((r, i) => renderCard(r, i)).join("")}</div>`);
    }
    feed.innerHTML = html.join("");
  }

  function saveResume(room) {
    if (!room?.url || !room?.title) return;
    try {
      const map = JSON.parse(localStorage.getItem(STORAGE_RESUME) || "{}");
      map[room.url] = { url: room.url, title: room.title, thumb: room.thumb || "/posters/scifi.jpg", posMs: state.posMs, durMs: state.durMs, at: Date.now() };
      localStorage.setItem(STORAGE_RESUME, JSON.stringify(map));
    } catch { /* noop */ }
  }

  let activeHls = null;

  function destroyHls() {
    if (activeHls) {
      try { activeHls.destroy(); } catch { /* noop */ }
      activeHls = null;
    }
  }

  function loadHlsScript() {
    if (window.Hls) return Promise.resolve(window.Hls);
    return new Promise((resolve, reject) => {
      const s = document.createElement("script");
      s.src = "https://cdn.jsdelivr.net/npm/hls.js@1.5.18/dist/hls.min.js";
      s.async = true;
      s.onload = () => (window.Hls ? resolve(window.Hls) : reject(new Error("Hls unavailable")));
      s.onerror = () => reject(new Error("Failed to load hls.js"));
      document.head.appendChild(s);
    });
  }

  function renderWebFallback(stage, url, embeddable) {
    const fallbackThumb = safeUrl(state.activeRoom?.thumb || "/posters/scifi.jpg");
    const safeHref = safeUrl(url);
    const canTry = embeddable !== false && safeHref && !safeHref.startsWith("/");
    stage.innerHTML = `<div class="stage-fallback">
      <img src="${esc(fallbackThumb)}" alt="" aria-hidden="true" />
      <p class="stage-fallback-title">${esc(state.activeRoom?.title || "Видео")}</p>
      <p class="stage-fallback-sub">${canTry ? "Этот сайт не даёт синхронизировать паузу. Можно открыть его прямо здесь или в новой вкладке." : "Этот сайт запрещает встраивание. Чат и реакции активны."}</p>
      <div class="stage-fallback-actions">
        ${canTry ? `<button type="button" class="btn-primary" data-try-iframe="${esc(safeHref)}">Открыть сайт здесь</button>` : ""}
        ${safeHref && !safeHref.startsWith("/") ? `<a href="${esc(safeHref)}" target="_blank" rel="noopener" class="${canTry ? "btn-secondary" : "btn-primary"}">Открыть в браузере</a>` : ""}
      </div>
    </div>`;
  }

  function mountSandboxedIframe(stage, url) {
    const safeHref = safeUrl(url);
    if (!safeHref || safeHref.startsWith("/")) return;
    stage.innerHTML = `<iframe src="${esc(safeHref)}" sandbox="allow-scripts allow-same-origin allow-forms allow-presentation allow-popups" allow="autoplay; fullscreen; picture-in-picture" allowfullscreen referrerpolicy="no-referrer-when-downgrade"></iframe>
      <a href="${esc(safeHref)}" target="_blank" rel="noopener" class="stage-ext-chip">Открыть в браузере</a>`;
  }

  function renderPlayerEmbed(url) {
    destroyHls();
    const stage = $("player-stage");
    const yt = parseYouTubeId(url);
    const vk = parseVkEmbed(url);
    const rt = parseRutubeEmbed(url);
    const vm = parseVimeoEmbed(url);
    const isHls = /\.m3u8(\?|$)/i.test(url);
    const isDirect = /\.(mp4|webm)(\?|$)/i.test(url);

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
    } else if (isHls) {
      stage.innerHTML = `<video id="direct-video" playsinline controls></video>`;
      $("btn-tap-play").classList.add("hidden");
      const vid = $("direct-video");
      if (vid && vid.canPlayType("application/vnd.apple.mpegurl")) {
        vid.src = safeUrl(url);
      } else if (vid) {
        loadHlsScript().then((Hls) => {
          if (!vid.isConnected) return;
          if (Hls.isSupported()) {
            const hls = new Hls({ enableWorker: true });
            hls.loadSource(safeUrl(url));
            hls.attachMedia(vid);
            activeHls = hls;
          } else {
            showToast("Браузер не поддерживает HLS (.m3u8)");
          }
        }).catch(() => showToast("Не удалось загрузить hls.js"));
      }
    } else if (isDirect) {
      stage.innerHTML = `<video id="direct-video" src="${esc(safeUrl(url))}" playsinline controls></video>`;
      $("btn-tap-play").classList.add("hidden");
    } else if (url.includes("soundcloud.com")) {
      const sc = `https://w.soundcloud.com/player/?url=${encodeURIComponent(url)}&color=%23ffffff&visual=true`;
      stage.innerHTML = `<iframe src="${esc(sc)}" allow="autoplay; encrypted-media" allowfullscreen></iframe>`;
      $("btn-tap-play").classList.add("hidden");
    } else {
      renderWebFallback(stage, url, state.activeRoom?.embeddable);
      $("btn-tap-play").classList.add("hidden");
    }
  }

  async function enrichRoomMeta(room) {
    if (!room?.url || !state.apiLive) return;
    if (!/^https?:\/\//i.test(room.url)) return;
    if (["youtube", "vk", "rutube", "vimeo", "soundcloud"].includes(room.provider)) return;
    if (/\.(mp4|webm|m3u8)(\?|$)/i.test(room.url)) return;
    const roomId = room.id;
    try {
      const resp = await fetch(`/api/page-meta?url=${encodeURIComponent(room.url)}`);
      if (!resp.ok) return;
      const meta = await resp.json();
      if (!state.activeRoom || state.activeRoom.id !== roomId) return;
      if (meta.title && (/^(новая комната|комната по ссылке|видео по ссылке)$/i.test(room.title) || !room.title)) {
        room.title = meta.title;
        $("room-title").textContent = meta.title;
      }
      if (meta.site) {
        $("room-sub").textContent = `${meta.site} · ${room.users || 1} зрителей`;
      }
      if (meta.image) {
        const img = safeUrl(meta.image);
        if (img) {
          room.thumb = img;
          const amb = $("room-ambient");
          if (amb) amb.style.backgroundImage = `url("${img}")`;
          const tapPoster = $("tap-play-poster");
          if (tapPoster) tapPoster.src = img;
        }
      }
      if (typeof meta.embeddable === "boolean") {
        room.embeddable = meta.embeddable;
      }
      const stage = $("player-stage");
      if (stage && stage.querySelector(".stage-fallback")) {
        renderWebFallback(stage, room.url, room.embeddable);
      }
      saveResume(room);
    } catch { /* ignore metadata errors */ }
  }

  function postPlayerCommand(play, seekSec) {
    const vid = $("player-stage")?.querySelector("video");
    if (vid) {
      if (typeof seekSec === "number") { try { vid.currentTime = seekSec; } catch { /* noop */ } }
      if (play) vid.play().catch(() => {}); else vid.pause();
      return;
    }
    const iframe = $("player-stage")?.querySelector("iframe");
    if (!iframe || !iframe.contentWindow) return;
    const src = iframe.getAttribute("src") || "";
    const cw = iframe.contentWindow;
    if (src.includes("youtube.com/embed/")) {
      try {
        cw.postMessage(JSON.stringify({ event: "command", func: play ? "playVideo" : "pauseVideo", args: [] }), "https://www.youtube.com");
        if (typeof seekSec === "number") cw.postMessage(JSON.stringify({ event: "command", func: "seekTo", args: [seekSec, true] }), "https://www.youtube.com");
      } catch { /* noop */ }
    } else if (src.includes("rutube.ru/play/embed/")) {
      try {
        cw.postMessage(JSON.stringify({ type: play ? "player:play" : "player:pause", data: {} }), "https://rutube.ru");
        if (typeof seekSec === "number") cw.postMessage(JSON.stringify({ type: "player:setCurrentTime", data: { time: seekSec } }), "https://rutube.ru");
      } catch { /* noop */ }
    } else if (src.includes("vkvideo.ru/video_ext.php")) {
      try {
        cw.postMessage(JSON.stringify({ method: play ? "play" : "pause" }), "*");
        if (typeof seekSec === "number") cw.postMessage(JSON.stringify({ method: "seek", time: seekSec }), "*");
      } catch { /* noop */ }
    }
  }

  function connectMercury(room) {
    if (state.ws) { try { state.ws.close(); } catch { /* noop */ } state.ws = null; }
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
        } else if (msg?.notification && msg.method === "react" && msg.data?.emoji) {
          spawnReactionBurst(String(msg.data.emoji));
        } else if (msg?.notification && (msg.method === "say" || msg.method === "chat")) {
          const d = msg.data || {};
          state.chatMessages.push({
            id: String(d.id || Date.now()),
            uid: d.from || d.userId || 0,
            name: d.name || "Участник",
            avatar: safeUrl(d.avatar || AVATARS[0]),
            text: d.text || d.message || "",
            replyText: d.replyText || "",
            time: new Date().toLocaleTimeString("ru-RU", { hour: "2-digit", minute: "2-digit" }),
            rx: {},
          });
          renderChat();
        }
      });
    } catch { /* noop */ }
  }

  function openRoom(room) {
    state.activeRoom = room;
    state.replyTarget = null;
    $("reply-bar")?.classList.add("hidden");
    state.chatMessages = [
      { id: "m-1", uid: 124689390, name: "Карина", avatar: AVATARS[0], text: "Звук отличный, включай на счёт три", time: "22:01", rx: { "👍": 2 } },
      { id: "m-2", uid: 201944112, name: "Артём", avatar: AVATARS[1], text: "Ждём ещё Данияра, он сейчас зайдёт", replyText: "Карина: Звук отличный", time: "22:02", rx: { "❤️": 1 } },
    ];
    state.playing = false;
    const savedPos = Number(room.resumeMs || 0);
    state.posMs = savedPos > 0 ? savedPos : 0;
    state.durMs = 0;
    const seek = $("room-seek");
    if (seek) {
      seek.value = "0";
      seek.style.background = "linear-gradient(90deg, #fff 0%, rgba(255,255,255,0.2) 0%)";
    }
    $("room-title").textContent = room.title;
    $("room-sub").textContent = `${providerLabel(room.provider)} · ${room.users || 1} зрителей`;
    const poster = safeUrl(room.thumb) || "/posters/scifi.jpg";
    const amb = $("room-ambient");
    if (amb) amb.style.backgroundImage = `url("${poster}")`;
    const tapPoster = $("tap-play-poster");
    if (tapPoster) tapPoster.src = poster;
    renderPlayerEmbed(room.url);
    renderParticipants();
    renderChat();
    updateRoomControls();
    switchView("room");
    if (!room.resumeMs) saveResume(room);
    enrichRoomMeta(room);
    connectMercury(room);
  }

  function renderParticipants() {
    const strip = $("room-participants");
    if (!strip) return;
    const live = state.activeRoom?.participants;
    const people = Array.isArray(live) && live.length
      ? live
      : [
          { id: state.session?.userId || 0, name: state.session?.name || "Вы", avatar: AVATARS[1], host: true },
          { id: 124689390, name: "Карина", avatar: AVATARS[0], host: false },
          { id: 201944112, name: "Артём", avatar: AVATARS[2], host: false },
          { id: 309811405, name: "София", avatar: AVATARS[3], host: false },
        ];
    strip.innerHTML = people.map((p) => `
      <button type="button" class="part-pill" data-open-profile="${esc(p.id)}">
        <img class="part-av" src="${esc(safeUrl(p.avatar) || AVATARS[0])}" alt="" />
        <span>${esc(p.name)}</span>
        ${p.host ? `<span class="part-host" title="Ведущий">★</span>` : ""}
      </button>
    `).join("");
  }

  function spawnReactionBurst(emoji) {
    const layer = $("rx-burst-layer");
    if (!layer) return;
    const el = document.createElement("span");
    el.className = "rx-burst-item";
    el.textContent = emoji;
    const dx = Math.round((Math.random() - 0.5) * 44);
    el.style.setProperty("--dx", `${dx}px`);
    layer.appendChild(el);
    setTimeout(() => el.remove(), 1550);
  }

  function updateRoomControls() {
    $("ico-room-play").innerHTML = state.playing
      ? `<rect x="5" y="4" width="3.5" height="12" rx="1"/><rect x="11.5" y="4" width="3.5" height="12" rx="1"/>`
      : `<path d="M6 4.5l10 5.5-10 5.5z" />`;
    $("room-time").textContent = `${fmtTime(state.posMs / 1000)} / ${fmtTime(state.durMs / 1000)}`;
    const seek = $("room-seek");
    if (seek) {
      const pct = state.durMs > 0 ? Math.min(100, Math.round((state.posMs / state.durMs) * 100)) : Number(seek.value || 0);
      seek.value = String(pct);
      seek.style.background = `linear-gradient(90deg, #fff ${pct}%, rgba(255,255,255,0.2) ${pct}%)`;
    }
    const cnt = $("chat-head-count");
    if (cnt) cnt.textContent = String(state.activeRoom?.users || 0);
  }

  function renderChat() {
    const log = $("chat-log");
    log.innerHTML = state.chatMessages.map((m) => `
      <div class="chat-msg">
        <span class="avatar avatar-sm"><img src="${esc(safeUrl(m.avatar) || AVATARS[0])}" alt="" /></span>
        <div class="chat-body">
          <div class="chat-author-row">
            <button type="button" class="chat-author" data-open-profile="${esc(m.uid || "")}">${esc(m.name)}</button>
            <span class="chat-time">${esc(m.time)}</span>
          </div>
          ${m.replyText ? `<div class="chat-quote">${esc(m.replyText)}</div>` : ""}
          <div class="chat-text">${esc(m.text)}</div>
          <div class="chat-rx-row">
            ${Object.entries(m.rx || {}).map(([em, cnt]) => `<button type="button" class="chat-rx-btn active" data-rx-id="${esc(m.id)}" data-rx-em="${esc(em)}">${esc(em)} ${esc(cnt)}</button>`).join("")}
            <span class="chat-hover-acts">
              <button type="button" class="chat-rx-btn" data-rx-id="${esc(m.id)}" data-rx-em="👍">👍</button>
              <button type="button" class="chat-rx-btn" data-reply-id="${esc(m.id)}">Ответить</button>
            </span>
          </div>
        </div>
      </div>
    `).join("");
    log.scrollTop = log.scrollHeight;
  }

  function switchView(name, opts) {
    const skipProfileFetch = Boolean(opts && opts.skipProfileFetch);
    state.view = name;
    document.body.classList.toggle("auth-active", name === "auth");
    for (const v of ["lobby", "room", "friends", "profile", "create", "auth"]) {
      $(`view-${v}`)?.classList.toggle("hidden", v !== name);
    }
    document.querySelectorAll("[data-nav]").forEach((el) => {
      el.classList.toggle("active", el.dataset.nav === name);
    });
    if (name === "lobby") startHeroTimer(); else stopHeroTimer();
    if (name === "friends") { loadFriends(); renderDmThreads(); }
    if (name === "profile" && !skipProfileFetch) openProfile(state.session?.userId || 0);
    if (name === "auth" && !(opts && opts.keepPending)) showAuthIdle();
    window.scrollTo({ top: 0 });
  }

  function renderDmThreads() {
    const tBox = $("dm-threads");
    const mBox = $("dm-messages");
    if (!tBox || !mBox) return;
    const threads = Object.values(DEMO_DMS);
    tBox.innerHTML = threads.map((t) => {
      const last = t.messages[t.messages.length - 1];
      return `<button type="button" class="dm-thread-btn${state.activeDmId === t.id ? " active" : ""}" data-dm-id="${esc(t.id)}">
        <span class="avatar avatar-sm"><img src="${esc(t.avatar)}" alt="" /></span>
        <div class="dm-thread-meta">
          <div class="dm-thread-name">${esc(t.name)}</div>
          <div class="dm-thread-preview">${esc(last ? last.text : "")}</div>
        </div>
      </button>`;
    }).join("");
    const active = DEMO_DMS[state.activeDmId];
    if (active) {
      $("dm-head").textContent = `${active.name} (${active.handle})`;
      const avWrap = $("dm-head-av");
      if (avWrap) {
        avWrap.innerHTML = `<img src="${esc(active.avatar)}" alt="" />`;
        avWrap.classList.remove("hidden");
      }
      mBox.innerHTML = active.messages.map((m) => `
        <div class="dm-bubble${m.own ? " own" : ""}">
          <div>${esc(m.text)}</div>
          <div class="dm-bubble-time">${esc(m.time)}</div>
        </div>
      `).join("");
      mBox.scrollTop = mBox.scrollHeight;
    }
  }

  function renderFriendsLiveStrip(list) {
    const strip = $("friends-live-strip");
    if (!strip) return;
    const watching = list.filter((f) => f.online && /смотрит|слушает/i.test(f.status || "")).slice(0, 3);
    if (!watching.length) { strip.classList.add("hidden"); return; }
    strip.classList.remove("hidden");
    strip.innerHTML = watching.map((f) => `
      <div class="fr-live-card">
        <div class="friend-av-wrap">
          <span class="avatar"><img src="${esc(safeUrl(f.avatar) || AVATARS[0])}" alt="" /></span>
          <span class="online-dot" aria-label="В сети"></span>
        </div>
        <div class="friend-meta">
          <div class="friend-name">${esc(f.name)}</div>
          <div class="friend-sub"><span class="fr-live-dot" aria-hidden="true"></span>${esc(f.status)}</div>
        </div>
        <button type="button" class="btn-secondary" data-join-friend="${esc(f.id)}">Зайти</button>
      </div>
    `).join("");
  }

  async function loadFriends() {
    const box = $("friends-panel-list");
    if (state.apiLive && state.session?.token) {
      try {
        const res = await apiFetch("friendships?limit=50");
        const arr = res?.data || res?.friends || [];
        state.friends = arr.map((f, idx) => {
          const u = f?.user || f || {};
          return {
            id: u.id, name: u.displayName || u.name || u.handle || `User ${u.id}`,
            handle: u.handle ? `@${String(u.handle).replace(/^@/, "")}` : "",
            avatar: pickAvatar(u) || AVATARS[idx % 4],
            online: Boolean(u.isOnline), status: u.isOnline ? "В сети" : "Не в сети",
          };
        }).filter((u) => u.id);
      } catch (err) { showToast(`Друзья: ${err.message}`); }
    }
    const list = state.friends.length ? state.friends : DEMO_FRIENDS;
    renderFriendsLiveStrip(list);
    const q = ($("friends-search-input")?.value || "").trim().toLowerCase();
    const filtered = list.filter((f) => !q || f.name.toLowerCase().includes(q) || (f.handle || "").toLowerCase().includes(q));
    if (!filtered.length) { box.innerHTML = `<div class="empty-state">Никого не найдено.</div>`; return; }
    box.innerHTML = filtered.map((f) => `
      <div class="friend-row">
        <div class="friend-av-wrap">
          <span class="avatar"><img src="${esc(safeUrl(f.avatar) || AVATARS[0])}" alt="" /></span>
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

  function renderProfileView(vm) {
    const root = $("profile-root");
    const today = new Date();
    today.setHours(0, 0, 0, 0);
    const cells = [];
    for (let i = 181; i >= 0; i -= 1) {
      const dt = new Date(today.getTime() - i * 86400000);
      const dateLbl = dt.toLocaleDateString("ru-RU", { day: "numeric", month: "short" });
      let lv = "";
      let mins = 0;
      if (vm.dayMap) {
        mins = vm.dayMap.get(`${dt.getFullYear()}-${dt.getMonth()}-${dt.getDate()}`) || 0;
        lv = mins <= 0 ? "" : mins < 30 ? "lv1" : mins < 90 ? "lv2" : mins < 180 ? "lv3" : "lv4";
      } else {
        const h = Math.sin((i + 1) * 12.9898) * 43758.5453;
        const r = h - Math.floor(h);
        lv = r < 0.36 ? "" : r < 0.62 ? "lv1" : r < 0.8 ? "lv2" : r < 0.92 ? "lv3" : "lv4";
        mins = lv === "" ? 0 : lv === "lv1" ? 20 : lv === "lv2" ? 65 : lv === "lv3" ? 130 : 210;
      }
      cells.push(`<div class="hm-cell ${lv}" title="${esc(dateLbl)}: ${mins} мин"></div>`);
    }
    const totalP = vm.providers.reduce((acc, [, v]) => acc + (Number(v) || 0), 0) || 1;
    const maxP = vm.providers.length ? Number(vm.providers[0][1]) : 1;
    const cover = safeUrl(vm.cover || vm.videos?.[0]?.thumb || "/posters/cosmos.jpg");
    const tabsData = {
      history: vm.videos || [],
      top: vm.topVideos || [],
      likes: vm.likes || [],
    };
    const renderVids = (arr) => arr.length
      ? `<div class="pf-vid-grid">${arr.map((v) => `<button type="button" class="pf-vid-card" data-launch-url="${esc(v.url)}" data-launch-title="${esc(v.title)}" data-launch-thumb="${esc(v.thumb)}">
          <img src="${esc(safeUrl(v.thumb) || "/posters/scifi.jpg")}" alt="" loading="lazy" />
          <div><div class="pv-vid-title">${esc(v.title)}</div><div class="pv-vid-sub">${esc(v.prov)}</div></div>
        </button>`).join("")}</div>`
      : `<div class="empty-state">Список пока пуст.</div>`;

    root.innerHTML = `
      <div class="pf-hero">
        <img class="pf-hero-bg" src="${esc(cover)}" alt="" aria-hidden="true" />
        <div class="pf-hero-inner">
          <div class="pf-identity">
            <div class="pf-id-left">
              <div class="pf-av-wrap">
                <img class="pf-av" src="${esc(safeUrl(vm.avatar) || AVATARS[1])}" alt="" />
                ${vm.online ? `<span class="pf-online" aria-label="В сети"></span>` : ""}
              </div>
              <div style="min-width:0">
                <h1 class="pf-name">${esc(vm.name)}</h1>
                <p class="pf-meta">${esc(vm.handle)}${vm.country ? ` · ${esc(vm.country)}` : ""}${vm.joined ? ` · с ${esc(vm.joined)} г.` : ""}${vm.online ? ` · <span class="status-inline">В сети</span>` : ""}</p>
              </div>
            </div>
            <div class="pf-actions">
              <button type="button" class="btn-secondary" id="btn-prof-login">${state.session?.token ? "Аккаунт" : "Войти в Rave"}</button>
            </div>
          </div>
          ${vm.bio ? `<p class="pf-bio">${esc(vm.bio)}</p>` : ""}
        </div>
      </div>

      <div class="pf-body">
        <div class="pf-stats">
          <div class="pf-stat"><div class="pf-stat-val">${vm.friends}</div><div class="pf-stat-lbl">Друзей</div></div>
          <div class="pf-stat"><div class="pf-stat-val">${fmtMinutes(vm.minutes)}</div><div class="pf-stat-lbl">Просмотрено</div></div>
          <div class="pf-stat"><div class="pf-stat-val">${fmtMinutes(vm.longestSession)}</div><div class="pf-stat-lbl">Макс. сессия</div></div>
          <div class="pf-stat"><div class="pf-stat-val">${vm.maxHosted}</div><div class="pf-stat-lbl">Пик в комнате</div></div>
        </div>

        <div class="pf-grid">
          <div class="pf-col-main">
            <div>
              <div class="pf-sec-head">
                <h2 class="section-title">Активность</h2>
                <span class="hm-legend">Меньше <span class="hm-dot"></span><span class="hm-dot lv1"></span><span class="hm-dot lv2"></span><span class="hm-dot lv3"></span><span class="hm-dot lv4"></span> Больше</span>
              </div>
              <div class="heatmap">${cells.join("")}</div>
            </div>

            <div>
              <div class="pf-tabs" role="tablist">
                <button type="button" role="tab" aria-selected="true" class="pf-tab active" data-pftab="history">История</button>
                ${tabsData.top.length ? `<button type="button" role="tab" aria-selected="false" class="pf-tab" data-pftab="top">Топ</button>` : ""}
                ${tabsData.likes.length ? `<button type="button" role="tab" aria-selected="false" class="pf-tab" data-pftab="likes">Лайки</button>` : ""}
              </div>
              <div id="pf-tab-content">${renderVids(tabsData.history)}</div>
            </div>
          </div>

          <div class="pf-col-side">
            ${vm.providers.length ? `<div>
              <h2 class="section-title">Платформы</h2>
              <div class="bar-list">${vm.providers.map(([k, v]) => {
                const share = Math.round((Number(v) / totalP) * 100);
                return `<div class="bar-row">
                  <div class="bar-top"><span>${esc(k)}</span><span class="bar-val">${fmtMinutes(v)} · ${share}%</span></div>
                  <div class="bar-track"><div class="bar-fill" style="width:${Math.max(4, Math.round((Number(v) / maxP) * 100))}%"></div></div>
                </div>`;
              }).join("")}</div>
            </div>` : ""}
            ${vm.channels?.length ? `<div>
              <h2 class="section-title">Топ каналов</h2>
              <div class="pf-chan-list">${vm.channels.map((c) => `<div class="pf-chan-row"><span>${esc(c.name)}</span><span class="pf-chan-meta">${esc(c.meta)}</span></div>`).join("")}</div>
            </div>` : ""}
            ${vm.genres?.length ? `<div>
              <h2 class="section-title">Любимые жанры</h2>
              <div class="chip-list">${vm.genres.map((g) => `<span class="tonal-chip">${esc(g)}</span>`).join("")}</div>
            </div>` : ""}
            ${vm.links?.length ? `<div>
              <h2 class="section-title">Ссылки</h2>
              <div class="pf-links">${vm.links.map((l) => `<a class="pf-link" href="${esc(l.url)}" target="_blank" rel="noopener">${esc(l.label)}</a>`).join("")}</div>
            </div>` : ""}
          </div>
        </div>
      </div>
    `;
    $("btn-prof-login")?.addEventListener("click", openAuthSheet);
    root.querySelectorAll(".pf-tab").forEach((btn) => {
      btn.addEventListener("click", () => {
        root.querySelectorAll(".pf-tab").forEach((b) => {
          b.classList.toggle("active", b === btn);
          b.setAttribute("aria-selected", b === btn ? "true" : "false");
        });
        const key = btn.dataset.pftab;
        const box = $("pf-tab-content");
        if (box) box.innerHTML = renderVids(tabsData[key] || []);
      });
    });
  }

  async function openProfile(uid) {
    if (!uid || !state.apiLive || !state.session?.token) {
      const demo = DEMO_FRIENDS.find((f) => Number(f.id) === Number(uid));
      renderProfileView(demo ? { ...DEMO_PROFILE, name: demo.name, handle: demo.handle, avatar: demo.avatar, online: demo.online, bio: demo.status } : DEMO_PROFILE);
      return;
    }
    $("profile-root").innerHTML = `<div class="pf-body" style="padding-top:110px"><div class="skel-card" style="max-height:220px"></div><div class="pf-stats" style="height:84px"></div></div>`;
    try {
      const json = await apiFetch(`profiles/${uid}?clientVersion=1`);
      const d = json?.data || json || {};
      const p = d.profile || d;
      const st = d.statistics || {};
      const sv = (x) => (x && typeof x === "object" && "value" in x ? x.value : x);
      const rawDays = st.raveTimeCharts?.days || d.raveTimeCharts?.days || [];
      const dayMap = new Map((Array.isArray(rawDays) ? rawDays : []).map((x) => {
        const dt = new Date(Number(x.date));
        return [`${dt.getFullYear()}-${dt.getMonth()}-${dt.getDate()}`, Number(x.value) || 0];
      }));
      const provSlices = d.categoriesAndProviders?.providers?.slices || {};
      const providers = Object.entries(provSlices)
        .filter(([k, v]) => Number(v) > 0 && !/^(PORNHUB|XVIDEOS|XHAMSTER|REDTUBE|XNXX)$/i.test(k))
        .sort((a, b) => Number(b[1]) - Number(a[1])).slice(0, 6);
      const catSlices = d.categoriesAndProviders?.categories?.slices || {};
      const genres = Object.entries(catSlices)
        .filter(([k, v]) => Number(v) > 0 && !/^(privacy|slices)$/i.test(k))
        .sort((a, b) => Number(b[1]) - Number(a[1])).slice(0, 8).map(([k]) => k);
      const mapVids = (arr) => (Array.isArray(arr) ? arr : [])
        .map((x) => x.video || x).filter((v) => v?.title).slice(0, 6).map((v) => ({
          title: v.title, prov: providerLabel(v.videoProvider || v.provider),
          thumb: pickThumb(v) || "/posters/scifi.jpg", url: safeUrl(v.url || v.videoUrl || ""),
        }));
      const videos = mapVids(d.activity?.history?.videos);
      const topVideos = mapVids(d.activity?.topVideos?.videos);
      const likes = mapVids(d.activity?.likes?.videos);
      const rawChans = Array.isArray(d.topChannels?.channels) ? d.topChannels.channels : [];
      const channels = rawChans.slice(0, 5).map((c) => ({
        name: c.name || c.title || "Канал",
        meta: c.minutes ? fmtMinutes(c.minutes) : (c.count ? `${c.count} видео` : ""),
      }));
      const rawSites = Array.isArray(d.connections?.sites) ? d.connections.sites : [];
      const links = rawSites.map((s) => ({
        label: s.name || s.platform || "Ссылка",
        url: safeUrl(s.url || s.link || ""),
      })).filter((l) => l.url && !l.url.startsWith("/"));
      const bioRaw = d.bio;
      const bio = typeof bioRaw === "string" ? bioRaw.trim() : (typeof bioRaw?.text === "string" ? bioRaw.text.trim() : "");
      renderProfileView({
        name: p.displayName || p.name || `User ${uid}`,
        handle: p.handle ? `@${String(p.handle).replace(/^@/, "")}` : `ID ${uid}`,
        country: String(p.country || "").toUpperCase(),
        joined: sv(st.joinDate) ? String(new Date(sv(st.joinDate)).getFullYear()) : "",
        online: Boolean(sv(st.isOnline)),
        avatar: pickAvatar(p) || AVATARS[1],
        cover: safeUrl(d.gallery?.data?.[0]?.url || videos[0]?.thumb || "/posters/cosmos.jpg"),
        bio,
        friends: sv(st.friends) ?? 0,
        minutes: sv(st.raveTime) || 0,
        longestSession: sv(st.longestSession) || 0,
        maxHosted: sv(st.largestHostedRave) ?? 0,
        dayMap,
        providers,
        genres,
        videos,
        topVideos,
        likes,
        channels,
        links,
      });
    } catch (err) {
      $("profile-root").innerHTML = `<div class="pf-body" style="padding-top:110px"><div class="empty-state">Ошибка профиля: ${esc(err.message)}</div></div>`;
    }
  }

  let searchEngine = "youtube";

  async function searchVideos(q) {
    const box = $("yt-results");
    if (q.trim().length < 2) { box.innerHTML = ""; return; }
    box.innerHTML = `<div class="empty-state">Поиск видео...</div>`;
    const endpoint = searchEngine === "rutube" ? "/api/rutube-search" : "/api/yt-search";
    try {
      const resp = await fetch(`${endpoint}?q=${encodeURIComponent(q.trim())}`);
      if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
      const data = await resp.json();
      const items = data.items || [];
      if (!items.length) { box.innerHTML = `<div class="empty-state">Ничего не найдено.</div>`; return; }
      box.innerHTML = items.map((it) => `
        <button type="button" class="yt-card" data-launch-url="${esc(it.url)}" data-launch-title="${esc(it.title)}" data-launch-thumb="${esc(it.thumb)}">
          <img src="${esc(it.thumb || "/posters/scifi.jpg")}" alt="" loading="lazy" />
          <div><div class="yt-row-title">${esc(it.title)}</div><div class="yt-row-sub">${esc(it.channel)}${it.duration ? ` · ${esc(it.duration)}` : ""}</div></div>
        </button>
      `).join("");
    } catch {
      box.innerHTML = `<div class="empty-state">Поиск временно недоступен.</div>`;
    }
  }

  // Events
  window.addEventListener("scroll", () => {
    $("app-header").classList.toggle("scrolled", window.scrollY > 16);
  }, { passive: true });

  $("btn-hero-join").addEventListener("click", () => {
    if (state.heroRoom) openRoom(state.heroRoom);
  });

  $("cinema-hero")?.addEventListener("mouseenter", stopHeroTimer);
  $("cinema-hero")?.addEventListener("mouseleave", startHeroTimer);
  $("hero-dots")?.addEventListener("click", (e) => {
    const dot = e.target.closest("[data-hero-idx]");
    if (!dot) return;
    setHeroIndex(Number(dot.dataset.heroIdx), true);
  });

  document.addEventListener("click", (e) => {
    const navEl = e.target.closest("[data-nav]");
    if (navEl) { e.preventDefault(); switchView(navEl.dataset.nav); return; }
    const roomBtn = e.target.closest("[data-room-id]");
    if (roomBtn) {
      const found = state.rooms.find((r) => r.id === roomBtn.dataset.roomId);
      if (found) openRoom(found);
      return;
    }
    const resumeBtn = e.target.closest("[data-resume-url]");
    if (resumeBtn) {
      openRoom({ id: `local-${Date.now()}`, title: resumeBtn.dataset.resumeTitle || "Видео", provider: detectProvider(resumeBtn.dataset.resumeUrl), url: resumeBtn.dataset.resumeUrl, users: 1 });
      return;
    }
    const launchBtn = e.target.closest("[data-launch-url]");
    if (launchBtn) {
      openRoom({ id: `web-${Date.now()}`, title: launchBtn.dataset.launchTitle || "Новая комната", provider: detectProvider(launchBtn.dataset.launchUrl), url: launchBtn.dataset.launchUrl, thumb: launchBtn.dataset.launchThumb || "", users: 1 });
      return;
    }
    const dmBtn = e.target.closest("[data-dm-id]");
    if (dmBtn) {
      state.activeDmId = dmBtn.dataset.dmId;
      $("friends-panel-dm")?.classList.add("is-chat-open");
      renderDmThreads();
      return;
    }
    const joinFriend = e.target.closest("[data-join-friend]");
    if (joinFriend) {
      const target = state.rooms[0] || DEMO_ROOMS[0];
      if (target) openRoom(target);
      return;
    }
    const openDm = e.target.closest("[data-open-dm-name]");
    if (openDm) {
      const found = Object.values(DEMO_DMS).find((t) => t.name === openDm.dataset.openDmName);
      if (found) state.activeDmId = found.id;
      $("friends-tabs").querySelector('[data-ftab="dm"]')?.click();
      $("friends-panel-dm")?.classList.add("is-chat-open");
      renderDmThreads();
      return;
    }
    const tryIframe = e.target.closest("[data-try-iframe]");
    if (tryIframe) {
      const stage = $("player-stage");
      if (stage) mountSandboxedIframe(stage, tryIframe.dataset.tryIframe);
      return;
    }
    const profBtn = e.target.closest("[data-open-profile]");
    if (profBtn && profBtn.dataset.openProfile !== undefined) {
      switchView("profile", { skipProfileFetch: true });
      openProfile(Number(profBtn.dataset.openProfile));
    }
  });

  $("source-tabs").addEventListener("click", (e) => {
    const tab = e.target.closest("[data-source]");
    if (!tab) return;
    state.source = tab.dataset.source;
    $("source-tabs").querySelectorAll(".strip-item").forEach((b) => {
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
    $("friends-tabs").querySelectorAll(".pf-tab").forEach((b) => {
      const on = b === tab;
      b.classList.toggle("active", on);
      b.setAttribute("aria-selected", on ? "true" : "false");
    });
    $("friends-panel-list").classList.toggle("hidden", isDm);
    $("friends-live-strip")?.classList.toggle("hidden", isDm);
    document.querySelector(".friends-search")?.classList.toggle("hidden", isDm);
    $("friends-panel-dm").classList.toggle("hidden", !isDm);
    if (!isDm) $("friends-panel-dm")?.classList.remove("is-chat-open");
  });
  $("btn-dm-back")?.addEventListener("click", () => {
    $("friends-panel-dm")?.classList.remove("is-chat-open");
  });

  $("lobby-search").addEventListener("input", (e) => { state.query = e.target.value; renderLobby(); });
  $("lobby-search").addEventListener("keydown", (e) => {
    if (e.key === "Enter" && /^https?:\/\//i.test(state.query.trim())) {
      const url = state.query.trim();
      openRoom({ id: `url-${Date.now()}`, title: "Комната по ссылке", provider: detectProvider(url), url, users: 1 });
    }
  });
  $("friends-search-input")?.addEventListener("input", loadFriends);
  $("btn-refresh-rooms")?.addEventListener("click", loadRooms);
  $("btn-retry-rooms")?.addEventListener("click", loadRooms);

  $("btn-open-create").addEventListener("click", () => switchView("create"));
  $("bnav-create").addEventListener("click", () => switchView("create"));
  $("btn-close-create").addEventListener("click", () => switchView("lobby"));

  const GOOGLE_CLIENT_ID = "357028413082-cmicufeck5hi8qvk2mthh9jinlo510s4.apps.googleusercontent.com";
  const FACEBOOK_CLIENT_ID = "554984407980755";
  const STORAGE_PENDING_AUTH = "rave_web_pending_auth";
  let authPollTimer = 0;
  let authPollGen = 0;
  let authPopup = null;
  let activePendingAuth = null;

  function loadPendingAuth() {
    try {
      const raw = localStorage.getItem(STORAGE_PENDING_AUTH);
      if (!raw) return null;
      const p = JSON.parse(raw);
      if (!p || !p.startedAt || Date.now() - p.startedAt > 10 * 60 * 1000) {
        localStorage.removeItem(STORAGE_PENDING_AUTH);
        return null;
      }
      return p;
    } catch { return null; }
  }

  function savePendingAuth(p) {
    activePendingAuth = p;
    try {
      if (p) localStorage.setItem(STORAGE_PENDING_AUTH, JSON.stringify(p));
      else localStorage.removeItem(STORAGE_PENDING_AUTH);
    } catch { /* noop */ }
  }

  function stopAuthPoll(clearSaved = true) {
    authPollGen += 1;
    if (authPollTimer) { clearTimeout(authPollTimer); authPollTimer = 0; }
    if (clearSaved) {
      if (authPopup && !authPopup.closed) { try { authPopup.close(); } catch { /* noop */ } }
      authPopup = null;
      savePendingAuth(null);
    }
  }

  function getOrCreateDeviceId() {
    try {
      const k = "rave_web_device_id";
      let id = localStorage.getItem(k);
      if (!id) {
        id = crypto.randomUUID ? crypto.randomUUID() : `web-${Date.now()}-${Math.random().toString(16).slice(2)}`;
        localStorage.setItem(k, id);
      }
      return id;
    } catch {
      return `web-${Date.now()}`;
    }
  }

  function showAuthIdle() {
    stopAuthPoll();
    $("auth-pending")?.classList.add("hidden");
    const hasSess = Boolean(state.session?.token);
    $("auth-account-box")?.classList.toggle("hidden", !hasSess);
    $("auth-choices")?.classList.toggle("hidden", hasSess);
    if (hasSess) {
      $("auth-acc-av").src = safeUrl(state.session.avatar || "/avatars/av2.jpg");
      $("auth-acc-name").textContent = state.session.name || `ID ${state.session.userId || ""}`;
      $("auth-acc-sub").textContent = state.session.handle ? `@${String(state.session.handle).replace(/^@/, "")}` : (state.session.email || "Подключено");
    }
  }

  function showAuthPending(text, fallbackUrl = "") {
    $("auth-choices")?.classList.add("hidden");
    $("auth-account-box")?.classList.add("hidden");
    $("auth-pending")?.classList.remove("hidden");
    $("auth-pending-text").textContent = text;
    const link = $("auth-pending-link");
    if (link) {
      if (fallbackUrl) {
        link.href = fallbackUrl;
        link.classList.remove("hidden");
      } else {
        link.classList.add("hidden");
      }
    }
  }

  function openAuthSheet() {
    switchView("auth");
  }

  async function finalizeAuth(provider, authData, userInfo) {
    showAuthPending("Завершаем вход в Rave...");
    const deviceId = getOrCreateDeviceId();
    const ssaid = deviceId.replace(/-/g, "");
    const resp = await fetch("/api/auth/complete", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ provider, authData, userInfo, deviceId, ssaid, lang: "ru" }),
    });
    const json = await resp.json().catch(() => ({}));
    if (!resp.ok || !json.session?.token) {
      throw new Error(json.error || `HTTP ${resp.status}`);
    }
    stopAuthPoll();
    saveSession(json.session);
    showToast(`Добро пожаловать, ${json.session.name || "Rave"}!`);
    switchView("lobby");
    loadRooms();
  }

  async function checkPendingBrowserAuth(pending, myGen) {
    if (!pending || myGen !== authPollGen) return false;
    if (Date.now() - pending.startedAt > 10 * 60 * 1000) {
      stopAuthPoll(true);
      showAuthIdle();
      showToast("Время ожидания входа истекло");
      return true;
    }
    const resp = await fetch(`/api/rave/desktop/session/${encodeURIComponent(pending.sessionId)}`, {
      headers: { "X-Rave-SSAID": pending.ssaid },
    });
    if (myGen !== authPollGen) return true;
    if (resp.status === 404 || !resp.ok) return false;
    const data = await resp.json();
    if (myGen !== authPollGen) return true;
    const accessToken = data?.authData?.accessToken || "";
    const id = data?.authData?.id || "";
    if (!accessToken || !id) {
      stopAuthPoll(true);
      showAuthIdle();
      showToast("Вход отменён");
      return true;
    }
    stopAuthPoll(true);
    const authData = pending.provider === "google"
      ? { id_token: accessToken, id }
      : { access_token: accessToken, id };
    const userInfo = {
      name: data?.userInfo?.name || "Rave User",
      avatar: data?.userInfo?.avatar || "",
      email: data?.userInfo?.email || "",
    };
    await finalizeAuth(pending.provider, authData, userInfo);
    return true;
  }

  function startPendingBrowserPoll(pending) {
    savePendingAuth(pending);
    const provLabel = pending.provider === "google" ? "Google" : "Facebook";
    const blockedNote = pending.popupBlocked
      ? "Браузер заблокировал всплывающее окно. Нажмите кнопку ниже, войдите и вернитесь сюда."
      : `Завершите вход в ${provLabel} в открытой вкладке и вернитесь сюда — вход завершится сам.`;
    showAuthPending(blockedNote, pending.loginUrl);
    const myGen = authPollGen;
    const tick = async () => {
      if (myGen !== authPollGen) return;
      try {
        const done = await checkPendingBrowserAuth(pending, myGen);
        if (done || myGen !== authPollGen) return;
        authPollTimer = setTimeout(tick, 2000);
      } catch (err) {
        if (myGen !== authPollGen) return;
        authPollTimer = setTimeout(tick, 3000);
      }
    };
    authPollTimer = setTimeout(tick, 1200);
  }

  function startBrowserLogin(provider) {
    if (!state.apiLive) {
      showToast("Сервер авторизации недоступен (проверьте интернет или VPN)");
      return;
    }
    stopAuthPoll(true);
    const deviceId = getOrCreateDeviceId();
    const ssaid = deviceId.replace(/-/g, "");
    const sessionId = crypto.randomUUID ? crypto.randomUUID() : `${Date.now()}-0000-4000-8000-${Math.floor(Math.random() * 1e12).toString(16).padStart(12, "0")}`;
    const appId = provider === "google" ? GOOGLE_CLIENT_ID : FACEBOOK_CLIENT_ID;
    const loginUrl = `https://rave.io/login.html?provider=${provider}&appId=${appId}&si=${sessionId}&noclose=1`;
    let popupBlocked = false;
    try {
      authPopup = window.open(loginUrl, "_blank", "noopener,width=500,height=660");
      if (!authPopup) popupBlocked = true;
    } catch {
      popupBlocked = true;
    }
    startPendingBrowserPoll({
      provider,
      sessionId,
      ssaid,
      loginUrl,
      popupBlocked,
      startedAt: Date.now(),
    });
  }

  function startPendingMojoPoll(pending) {
    savePendingAuth(pending);
    showAuthPending(`Письмо отправлено на ${pending.email}. Откройте ссылку в письме и вернитесь сюда.`);
    const myGen = authPollGen;
    const tick = async () => {
      if (myGen !== authPollGen) return;
      if (Date.now() - pending.startedAt > 10 * 60 * 1000) {
        stopAuthPoll(true);
        showAuthIdle();
        showToast("Время ожидания ссылки истекло");
        return;
      }
      try {
        const stResp = await fetch(`/api/auth/mojo/status?state_id=${encodeURIComponent(pending.stateId)}`);
        if (myGen !== authPollGen) return;
        if (!stResp.ok) {
          authPollTimer = setTimeout(tick, 2500);
          return;
        }
        const st = await stResp.json();
        if (myGen !== authPollGen) return;
        if (!st.authenticated) {
          authPollTimer = setTimeout(tick, 2500);
          return;
        }
        stopAuthPoll(true);
        await finalizeAuth("mojo", st.authData, st.userInfo);
      } catch {
        if (myGen !== authPollGen) return;
        authPollTimer = setTimeout(tick, 3500);
      }
    };
    authPollTimer = setTimeout(tick, 1500);
  }

  async function startMojoLogin(email) {
    if (!state.apiLive) {
      showToast("Сервер авторизации недоступен (проверьте интернет или VPN)");
      return;
    }
    stopAuthPoll(true);
    showAuthPending("Отправляем письмо со ссылкой...");
    try {
      const resp = await fetch("/api/auth/mojo/start", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ email, lang: "ru" }),
      });
      const data = await resp.json().catch(() => ({}));
      if (!resp.ok || !data.stateId) {
        throw new Error(data.error || `HTTP ${resp.status}`);
      }
      startPendingMojoPoll({
        provider: "mojo",
        stateId: data.stateId,
        email,
        startedAt: Date.now(),
      });
    } catch (err) {
      showAuthIdle();
      showToast(`Email вход: ${err.message}`);
    }
  }

  let lastResumeCheckAt = 0;
  function resumePendingAuthNow(force = false) {
    if (state.session?.token) return;
    const now = Date.now();
    if (!force && now - lastResumeCheckAt < 800) return;
    lastResumeCheckAt = now;
    const p = activePendingAuth || loadPendingAuth();
    if (!p) return;
    if (authPollTimer) { clearTimeout(authPollTimer); authPollTimer = 0; }
    authPollGen += 1;
    if (state.view !== "auth") switchView("auth", { keepPending: true });
    if (p.provider === "mojo" && p.stateId) {
      startPendingMojoPoll(p);
    } else if (p.sessionId && p.ssaid) {
      startPendingBrowserPoll(p);
    }
  }

  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible" && (activePendingAuth || loadPendingAuth())) {
      resumePendingAuthNow(false);
    }
  });
  window.addEventListener("pageshow", () => {
    if (activePendingAuth || loadPendingAuth()) resumePendingAuthNow(false);
  });
  window.addEventListener("focus", () => {
    if (activePendingAuth || loadPendingAuth()) resumePendingAuthNow(false);
  });

  $("btn-header-signin")?.addEventListener("click", () => switchView("auth"));
  $("btn-header-avatar").addEventListener("click", () => switchView("auth"));
  $("btn-auth-skip")?.addEventListener("click", () => {
    stopAuthPoll();
    try { sessionStorage.setItem("rave_web_guest", "1"); } catch { /* noop */ }
    switchView("lobby");
  });
  $("btn-auth-go-lobby")?.addEventListener("click", () => switchView("lobby"));
  $("btn-auth-cancel")?.addEventListener("click", showAuthIdle);
  $("btn-auth-recheck")?.addEventListener("click", () => {
    const p = activePendingAuth || loadPendingAuth();
    if (!p) { showAuthIdle(); return; }
    showToast("Проверяем статус входа...");
    resumePendingAuthNow(true);
  });
  $("btn-login-google")?.addEventListener("click", () => startBrowserLogin("google"));
  $("btn-login-facebook")?.addEventListener("click", () => startBrowserLogin("facebook"));
  $("auth-email-form")?.addEventListener("submit", (e) => {
    e.preventDefault();
    const email = $("auth-email-input")?.value.trim() || "";
    if (!email) return;
    startMojoLogin(email);
  });

  $("auth-token-form").addEventListener("submit", (e) => {
    e.preventDefault();
    const token = $("auth-token-input").value.trim().replace(/^r:/i, "");
    const uid = Number($("auth-uid-input").value.trim()) || 0;
    if (!token) return;
    const deviceId = getOrCreateDeviceId();
    saveSession({ token, userId: uid, name: uid ? `ID ${uid}` : "Rave", deviceId, ssaid: deviceId.replace(/-/g, "") });
    showToast("Сессия сохранена на устройстве");
    switchView("lobby");
    loadRooms();
  });
  $("btn-auth-logout").addEventListener("click", () => {
    stopAuthPoll();
    saveSession(null);
    try { sessionStorage.removeItem("rave_web_guest"); } catch { /* noop */ }
    showToast("Вы вышли из аккаунта");
    showAuthIdle();
    loadRooms();
  });

  $("create-url-form").addEventListener("submit", (e) => {
    e.preventDefault();
    const url = safeUrl($("create-url-input").value);
    if (!url || url.startsWith("/")) { showToast("Введите корректную ссылку http/https"); return; }
    $("create-url-input").value = "";
    openRoom({ id: `url-${Date.now()}`, title: "Новая комната", provider: detectProvider(url), url, users: 1 });
  });
  $("create-search-form").addEventListener("submit", (e) => { e.preventDefault(); searchVideos($("create-search-input").value); });
  $("create-search-tabs")?.addEventListener("click", (e) => {
    const tab = e.target.closest("[data-engine]");
    if (!tab) return;
    searchEngine = tab.dataset.engine === "rutube" ? "rutube" : "youtube";
    $("create-search-tabs").querySelectorAll(".pf-tab").forEach((b) => {
      const on = b === tab;
      b.classList.toggle("active", on);
      b.setAttribute("aria-selected", on ? "true" : "false");
    });
    const q = $("create-search-input")?.value.trim() || "";
    if (q.length >= 2) searchVideos(q);
  });
  document.querySelectorAll("[data-ext-search]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const q = encodeURIComponent($("create-search-input")?.value.trim() || "фильмы онлайн");
      const kind = btn.dataset.extSearch;
      const target = kind === "vk"
        ? `https://vkvideo.ru/?q=${q}`
        : `https://www.google.com/search?q=${q}`;
      window.open(target, "_blank", "noopener");
      showToast("Скопируй ссылку на видео и нажми «Вставить»");
    });
  });
  $("btn-paste-url")?.addEventListener("click", async () => {
    try {
      const text = (await navigator.clipboard.readText()).trim();
      const match = text.match(/https?:\/\/\S+/i);
      const url = safeUrl(match ? match[0] : text);
      if (!url || url.startsWith("/")) { showToast("В буфере нет ссылки http/https"); return; }
      $("create-url-input").value = url;
      showToast("Ссылка вставлена");
    } catch {
      showToast("Вставьте ссылку вручную в поле");
      $("create-url-input")?.focus();
    }
  });

  $("btn-leave-room").addEventListener("click", () => {
    destroyHls();
    if (state.ws) { try { state.ws.close(); } catch { /* noop */ } state.ws = null; }
    $("player-stage").innerHTML = "";
    state.activeRoom = null;
    switchView("lobby");
  });
  $("btn-room-share").addEventListener("click", async () => {
    const text = state.activeRoom?.url || location.href;
    try { await navigator.clipboard.writeText(text); showToast("Ссылка скопирована"); } catch { showToast(text); }
  });
  $("btn-tap-play").addEventListener("click", () => { $("btn-tap-play").classList.add("hidden"); state.playing = true; postPlayerCommand(true); updateRoomControls(); });
  $("btn-room-play").addEventListener("click", () => { state.playing = !state.playing; postPlayerCommand(state.playing); updateRoomControls(); });
  $("btn-room-back10")?.addEventListener("click", () => {
    state.posMs = Math.max(0, state.posMs - 10000);
    postPlayerCommand(state.playing, Math.floor(state.posMs / 1000));
    updateRoomControls();
  });
  $("btn-room-fwd10")?.addEventListener("click", () => {
    state.posMs = state.durMs > 0 ? Math.min(state.durMs, state.posMs + 10000) : state.posMs + 10000;
    postPlayerCommand(state.playing, Math.floor(state.posMs / 1000));
    updateRoomControls();
  });
  $("room-seek")?.addEventListener("input", (e) => {
    const pct = Number(e.target.value) || 0;
    e.target.style.background = `linear-gradient(90deg, #fff ${pct}%, rgba(255,255,255,0.2) ${pct}%)`;
    if (state.durMs > 0) {
      state.posMs = Math.round((pct / 100) * state.durMs);
      $("room-time").textContent = `${fmtTime(state.posMs / 1000)} / ${fmtTime(state.durMs / 1000)}`;
    }
  });
  $("room-seek")?.addEventListener("change", (e) => {
    const pct = Number(e.target.value) || 0;
    if (state.durMs > 0) postPlayerCommand(state.playing, Math.floor((pct / 100) * (state.durMs / 1000)));
  });
  $("btn-room-theater")?.addEventListener("click", () => {
    const layout = $("room-layout");
    const btn = $("btn-room-theater");
    const on = layout?.classList.toggle("theater");
    btn?.classList.toggle("active", Boolean(on));
  });
  $("room-react-bar")?.addEventListener("click", (e) => {
    const btn = e.target.closest("[data-burst]");
    if (!btn) return;
    const em = btn.dataset.burst;
    spawnReactionBurst(em);
    if (state.ws && state.ws.readyState === WebSocket.OPEN) {
      try { state.ws.send(JSON.stringify({ request: true, id: state.wsSeq++, method: "react", data: { emoji: em } })); } catch { /* noop */ }
    }
  });
  $("btn-room-mute")?.addEventListener("click", () => {
    state.muted = !state.muted;
    const vid = $("player-stage")?.querySelector("video");
    if (vid) vid.muted = state.muted;
    $("btn-room-mute").style.opacity = state.muted ? "0.45" : "1";
    showToast(state.muted ? "Звук выключен" : "Звук включён");
  });
  $("btn-room-sync").addEventListener("click", () => { postPlayerCommand(state.playing, Math.floor(state.posMs / 1000)); showToast("Плеер синхронизирован"); });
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
      if (msg) { msg.rx = msg.rx || {}; msg.rx[rxBtn.dataset.rxEm] = (msg.rx[rxBtn.dataset.rxEm] || 0) + 1; renderChat(); }
      return;
    }
    const rpBtn = e.target.closest("[data-reply-id]");
    if (rpBtn) {
      const msg = state.chatMessages.find((m) => m.id === rpBtn.dataset.replyId);
      if (msg) { state.replyTarget = `${msg.name}: ${msg.text.slice(0, 60)}`; $("reply-bar-text").textContent = state.replyTarget; $("reply-bar").classList.remove("hidden"); $("chat-input")?.focus(); }
    }
  });
  $("btn-reply-clear")?.addEventListener("click", () => { state.replyTarget = null; $("reply-bar")?.classList.add("hidden"); });

  $("chat-form").addEventListener("submit", (e) => {
    e.preventDefault();
    const txt = $("chat-input").value.trim();
    if (!txt) return;
    $("chat-input").value = "";
    const replyText = state.replyTarget || "";
    state.replyTarget = null;
    $("reply-bar")?.classList.add("hidden");
    state.chatMessages.push({
      id: `local-${Date.now()}`, uid: state.session?.userId || 0, name: state.session?.name || "Вы",
      avatar: AVATARS[1], text: txt, replyText,
      time: new Date().toLocaleTimeString("ru-RU", { hour: "2-digit", minute: "2-digit" }), rx: {},
    });
    renderChat();
    if (state.ws && state.ws.readyState === WebSocket.OPEN) {
      try { state.ws.send(JSON.stringify({ request: true, id: state.wsSeq++, method: "say", data: { text: txt } })); } catch { /* noop */ }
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
      active.messages.push({ own: true, text: txt, time: new Date().toLocaleTimeString("ru-RU", { hour: "2-digit", minute: "2-digit" }) });
      renderDmThreads();
    }
  });

  updateHeaderAvatar();
  let sharedUrl = "";
  try {
    const sp = new URLSearchParams(location.search);
    const rawShared = sp.get("url") || sp.get("text") || "";
    const m = rawShared.match(/https?:\/\/\S+/i);
    if (m) sharedUrl = safeUrl(m[0]);
  } catch { /* noop */ }
  if (sharedUrl && !sharedUrl.startsWith("/")) {
    try { history.replaceState(null, "", location.pathname); } catch { /* noop */ }
    openRoom({ id: `share-${Date.now()}`, title: "Видео по ссылке", provider: detectProvider(sharedUrl), url: sharedUrl, users: 1 });
  } else {
    let skipWelcome = false;
    try { skipWelcome = sessionStorage.getItem("rave_web_guest") === "1"; } catch { /* noop */ }
    if (!state.session?.token && !skipWelcome) {
      switchView("auth");
    }
  }
  checkEdgeHealth().then(() => {
    if (!state.session?.token && loadPendingAuth()) {
      resumePendingAuthNow();
    }
    return loadRooms();
  });
})();
