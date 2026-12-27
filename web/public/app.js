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
    if (!s || s.startsWith("/")) return null;
    try {
      const u = new URL(s);
      if (!/(vkvideo\.ru|vk\.com|vk\.ru)$/i.test(u.hostname)) return null;
      const m = `${u.searchParams.get("z") || ""} ${u.pathname}`.match(/video(-?\d+)_(\d+)/);
      return m ? `https://vkvideo.ru/video_ext.php?oid=${m[1]}&id=${m[2]}&hd=2` : null;
    } catch { return null; }
  }

  function parseRutubeEmbed(raw) {
    const s = safeUrl(raw);
    if (!s || s.startsWith("/")) return null;
    try {
      const u = new URL(s);
      if (!u.hostname.endsWith("rutube.ru")) return null;
      const m = u.pathname.match(/\/(?:video|shorts|play\/embed)\/([a-zA-Z0-9_-]{10,48})/);
      return m ? `https://rutube.ru/play/embed/${m[1]}/` : null;
    } catch { return null; }
  }

  function parseVimeoEmbed(raw) {
    const s = safeUrl(raw);
    if (!s || s.startsWith("/")) return null;
    try {
      const u = new URL(s);
      if (!u.hostname.endsWith("vimeo.com")) return null;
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

  async function loadRooms() {
    const notice = $("mode-notice");
    if (state.apiLive && state.session?.token) {
      notice.classList.add("hidden");
      const dev = encodeURIComponent(state.session.deviceId || getOrCreateDeviceId());
      const mkPath = (kind, lim) =>
        `meshes/self?deviceId=${dev}&public=${kind === "public"}&friends=${kind === "friends"}&local=${kind === "local"}&invited=${kind === "invited"}&limit=${lim}&lang=en`;
      try {
        const results = await Promise.allSettled([
          apiFetch(mkPath("invited", 12)),
          apiFetch(mkPath("friends", 12)),
          apiFetch(mkPath("public", 24)),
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
        if (merged.length) {
          state.rooms = merged;
          renderLobby();
          return;
        }
        if (errs.length === results.length) {
          notice.textContent = `Ошибка загрузки комнат (${errs[0]}).`;
          notice.classList.remove("hidden");
        } else {
          notice.textContent = "Активных комнат сейчас нет. Создайте свою!";
          notice.classList.remove("hidden");
          state.rooms = [];
          renderLobby();
          return;
        }
      } catch (err) {
        notice.textContent = `Ошибка загрузки комнат (${err.message}).`;
        notice.classList.remove("hidden");
      }
    } else if (state.apiLive) {
      notice.textContent = "Войдите в аккаунт Rave, чтобы видеть живые комнаты и друзей.";
      notice.classList.remove("hidden");
    } else {
      notice.textContent = "Локальный предпросмотр. Подключите Cloudflare Worker для живых комнат.";
      notice.classList.remove("hidden");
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
        <img class="continue-thumb" src="${esc(thumb)}" alt="" loading="lazy" />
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
      const sc = `https://w.soundcloud.com/player/?url=${encodeURIComponent(url)}&color=%23ffffff&visual=true`;
      stage.innerHTML = `<iframe src="${esc(sc)}" allow="autoplay; encrypted-media" allowfullscreen></iframe>`;
      $("btn-tap-play").classList.add("hidden");
    } else {
      const fallbackThumb = safeUrl(state.activeRoom?.thumb || "/posters/scifi.jpg");
      stage.innerHTML = `<img src="${esc(fallbackThumb)}" alt="" style="width:100%;height:100%;object-fit:cover" />`;
      $("btn-tap-play").classList.add("hidden");
    }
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
    state.muted = false;
    state.chatMessages = [
      { id: "m-1", uid: 124689390, name: "Карина", avatar: AVATARS[0], text: "Звук отличный, включай на счёт три", time: "22:01", rx: { "👍": 2 } },
      { id: "m-2", uid: 201944112, name: "Артём", avatar: AVATARS[1], text: "Ждём ещё Данияра, он сейчас зайдёт", replyText: "Карина: Звук отличный", time: "22:02", rx: { "❤️": 1 } },
    ];
    state.playing = false;
    state.posMs = 0;
    state.durMs = 0;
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
    saveResume(room);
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

  function updateRoomControls() {
    $("ico-room-play").innerHTML = state.playing
      ? `<rect x="5" y="4" width="3.5" height="12" rx="1"/><rect x="11.5" y="4" width="3.5" height="12" rx="1"/>`
      : `<path d="M6 4.5l10 5.5-10 5.5z" />`;
    $("room-time").textContent = `${fmtTime(state.posMs / 1000)} / ${fmtTime(state.durMs / 1000)}`;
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
            ${Object.entries(m.rx || {}).map(([em, cnt]) => `<button type="button" class="chat-rx-btn active" data-rx-id="${esc(m.id)}" data-rx-em="${esc(em)}">${em} ${cnt}</button>`).join("")}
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

  function switchView(name) {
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
    if (name === "profile") openProfile(state.session?.userId || 0);
    if (name === "auth") showAuthIdle();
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
      let lv = "";
      if (vm.dayMap) {
        const dt = new Date(today.getTime() - i * 86400000);
        const val = vm.dayMap.get(`${dt.getFullYear()}-${dt.getMonth()}-${dt.getDate()}`) || 0;
        lv = val <= 0 ? "" : val < 30 ? "lv1" : val < 90 ? "lv2" : val < 180 ? "lv3" : "lv4";
      } else {
        const h = Math.sin((i + 1) * 12.9898) * 43758.5453;
        const r = h - Math.floor(h);
        lv = r < 0.36 ? "" : r < 0.62 ? "lv1" : r < 0.8 ? "lv2" : r < 0.92 ? "lv3" : "lv4";
      }
      cells.push(`<div class="hm-cell ${lv}"></div>`);
    }
    const maxP = vm.providers.length ? Number(vm.providers[0][1]) : 1;
    root.innerHTML = `
      <div class="profile-banner-card">
        <div class="profile-banner"></div>
        <div class="profile-banner-body">
          <div class="profile-head-v3">
            <span class="profile-av-ring"><span class="avatar avatar-lg"><img src="${esc(safeUrl(vm.avatar) || AVATARS[1])}" alt="" /></span></span>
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
      <div>
        <h2 class="section-title">Активность</h2>
        <div class="heatmap">${cells.join("")}</div>
      </div>
      ${vm.providers.length ? `<div>
        <h2 class="section-title">Платформы</h2>
        <div class="bar-list">${vm.providers.map(([k, v]) => `<div class="bar-row">
          <span>${esc(k)}</span>
          <div class="bar-track"><div class="bar-fill" style="width:${Math.max(4, Math.round((Number(v) / maxP) * 100))}%"></div></div>
          <span>${fmtMinutes(v)}</span>
        </div>`).join("")}</div>
      </div>` : ""}
      ${vm.genres?.length ? `<div>
        <h2 class="section-title">Любимые жанры</h2>
        <div class="chip-list">${vm.genres.map((g) => `<span class="tonal-chip">${esc(g)}</span>`).join("")}</div>
      </div>` : ""}
      ${vm.videos?.length ? `<div>
        <h2 class="section-title">Недавно смотрел</h2>
        <div class="pv-video-grid">${vm.videos.map((v) => `<button type="button" class="pv-vid-item" data-launch-url="${esc(v.url)}" data-launch-title="${esc(v.title)}" data-launch-thumb="${esc(v.thumb)}">
          <img class="pv-vid-thumb" src="${esc(safeUrl(v.thumb) || "/posters/scifi.jpg")}" alt="" loading="lazy" />
          <div><div class="pv-vid-title">${esc(v.title)}</div><div class="pv-vid-sub">${esc(v.prov)}</div></div>
        </button>`).join("")}</div>
      </div>` : ""}
    `;
    $("btn-prof-login")?.addEventListener("click", openAuthSheet);
  }

  async function openProfile(uid) {
    if (!uid || !state.apiLive || !state.session?.token) {
      const demo = DEMO_FRIENDS.find((f) => Number(f.id) === Number(uid));
      renderProfileView(demo ? { ...DEMO_PROFILE, name: demo.name, handle: demo.handle, avatar: demo.avatar, online: demo.online, bio: demo.status } : DEMO_PROFILE);
      return;
    }
    $("profile-root").innerHTML = `<div class="empty-state">Загрузка профиля</div>`;
    try {
      const json = await apiFetch(`profiles/${uid}?clientVersion=1`);
      const d = json?.data || json || {};
      const p = d.profile || d;
      const st = d.statistics || {};
      const sv = (x) => (x && typeof x === "object" && "value" in x ? x.value : x);
      const days = Array.isArray(st.raveTimeCharts?.days) ? st.raveTimeCharts.days : [];
      const dayMap = new Map(days.map((x) => {
        const dt = new Date(Number(x.date));
        return [`${dt.getFullYear()}-${dt.getMonth()}-${dt.getDate()}`, Number(x.value) || 0];
      }));
      const provSlices = d.categoriesAndProviders?.providers?.slices || {};
      const providers = Object.entries(provSlices)
        .filter(([k, v]) => Number(v) > 0 && !/^(PORNHUB|XVIDEOS|XHAMSTER|REDTUBE|XNXX)$/i.test(k))
        .sort((a, b) => Number(b[1]) - Number(a[1])).slice(0, 5);
      const rawVids = Array.isArray(d.activity?.history?.videos) ? d.activity.history.videos : [];
      const videos = rawVids.map((x) => x.video || x).filter((v) => v?.title).slice(0, 4).map((v) => ({
        title: v.title, prov: providerLabel(v.videoProvider || v.provider),
        thumb: safeUrl(v.thumbnail || "/posters/scifi.jpg"), url: safeUrl(v.url || ""),
      }));
      renderProfileView({
        name: p.displayName || p.name || `User ${uid}`,
        handle: p.handle ? `@${String(p.handle).replace(/^@/, "")}` : `ID ${uid}`,
        country: String(p.country || "").toUpperCase(),
        joined: sv(st.joinDate) ? String(new Date(sv(st.joinDate)).getFullYear()) : "",
        online: Boolean(sv(st.isOnline)),
        avatar: safeUrl(p.displayAvatar || p.avatar || "") || AVATARS[1],
        bio: typeof d.bio === "string" ? d.bio : (d.bio?.text || d.bio?.bio || ""),
        friends: sv(st.friends) ?? 0,
        minutes: sv(st.raveTime) || 0,
        longestSession: sv(st.longestSession) || 0,
        maxHosted: sv(st.largestHostedRave) ?? 0,
        dayMap,
        providers,
        genres: [],
        videos,
      });
    } catch (err) {
      $("profile-root").innerHTML = `<div class="empty-state">Ошибка профиля: ${esc(err.message)}</div>`;
    }
  }

  async function searchYouTube(q) {
    const box = $("yt-results");
    if (q.trim().length < 2) { box.innerHTML = ""; return; }
    box.innerHTML = `<div class="empty-state">Поиск видео</div>`;
    try {
      const resp = await fetch(`/api/yt-search?q=${encodeURIComponent(q.trim())}`);
      if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
      const data = await resp.json();
      const items = data.items || [];
      if (!items.length) { box.innerHTML = `<div class="empty-state">Ничего не найдено.</div>`; return; }
      box.innerHTML = items.map((it) => `
        <button type="button" class="yt-card" data-launch-url="${esc(it.url)}" data-launch-title="${esc(it.title)}" data-launch-thumb="${esc(it.thumb)}">
          <img src="${esc(it.thumb)}" alt="" loading="lazy" />
          <div><div class="yt-row-title">${esc(it.title)}</div><div class="yt-row-sub">${esc(it.channel)}${it.duration ? ` · ${esc(it.duration)}` : ""}</div></div>
        </button>
      `).join("");
    } catch {
      box.innerHTML = `<div class="empty-state">Поиск YouTube доступен после подключения Cloudflare Worker.</div>`;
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
    if (dmBtn) { state.activeDmId = dmBtn.dataset.dmId; renderDmThreads(); return; }
    const openDm = e.target.closest("[data-open-dm-name]");
    if (openDm) {
      const found = Object.values(DEMO_DMS).find((t) => t.name === openDm.dataset.openDmName);
      if (found) state.activeDmId = found.id;
      $("friends-tabs").querySelector('[data-ftab="dm"]')?.click();
      renderDmThreads();
      return;
    }
    const profBtn = e.target.closest("[data-open-profile]");
    if (profBtn && profBtn.dataset.openProfile !== undefined) {
      switchView("profile");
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
    $("friends-tabs").querySelectorAll(".seg-tab").forEach((b) => {
      const on = b === tab;
      b.classList.toggle("active", on);
      b.setAttribute("aria-selected", on ? "true" : "false");
    });
    $("friends-panel-list").classList.toggle("hidden", isDm);
    document.querySelector(".friends-search")?.classList.toggle("hidden", isDm);
    $("friends-panel-dm").classList.toggle("hidden", !isDm);
  });

  $("lobby-search").addEventListener("input", (e) => { state.query = e.target.value; renderLobby(); });
  $("lobby-search").addEventListener("keydown", (e) => {
    if (e.key === "Enter" && /^https?:\/\//i.test(state.query.trim())) {
      const url = state.query.trim();
      openRoom({ id: `url-${Date.now()}`, title: "Комната по ссылке", provider: detectProvider(url), url, users: 1 });
    }
  });
  $("friends-search-input")?.addEventListener("input", loadFriends);

  $("btn-open-create").addEventListener("click", () => switchView("create"));
  $("bnav-create").addEventListener("click", () => switchView("create"));
  $("btn-close-create").addEventListener("click", () => switchView("lobby"));

  const GOOGLE_CLIENT_ID = "357028413082-cmicufeck5hi8qvk2mthh9jinlo510s4.apps.googleusercontent.com";
  const FACEBOOK_CLIENT_ID = "554984407980755";
  let authPollTimer = 0;
  let authPopup = null;

  function stopAuthPoll() {
    if (authPollTimer) { clearInterval(authPollTimer); authPollTimer = 0; }
    if (authPopup && !authPopup.closed) { try { authPopup.close(); } catch { /* noop */ } }
    authPopup = null;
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

  function startBrowserLogin(provider) {
    if (!state.apiLive) {
      showToast("Вход доступен только через подключённый Cloudflare Worker");
      return;
    }
    stopAuthPoll();
    const deviceId = getOrCreateDeviceId();
    const ssaid = deviceId.replace(/-/g, "");
    const sessionId = crypto.randomUUID ? crypto.randomUUID() : `${Date.now()}-0000-4000-8000-${Math.floor(Math.random() * 1e12).toString(16).padStart(12, "0")}`;
    const appId = provider === "google" ? GOOGLE_CLIENT_ID : FACEBOOK_CLIENT_ID;
    const loginUrl = `https://rave.io/login.html?provider=${provider}&appId=${appId}&si=${sessionId}`;
    authPopup = window.open(loginUrl, "rave_auth", "width=500,height=660,menubar=no,toolbar=no");
    showAuthPending(
      `Завершите вход в ${provider === "google" ? "Google" : "Facebook"} в открывшемся окне...`,
      loginUrl
    );
    const startedAt = Date.now();
    authPollTimer = setInterval(async () => {
      if (Date.now() - startedAt > 5 * 60 * 1000) {
        stopAuthPoll();
        showAuthIdle();
        showToast("Время ожидания входа истекло");
        return;
      }
      try {
        const resp = await fetch(`/api/rave/desktop/session/${encodeURIComponent(sessionId)}`, {
          headers: { "X-Rave-SSAID": ssaid },
        });
        if (resp.status === 404) return;
        if (!resp.ok) return;
        const data = await resp.json();
        const accessToken = data?.authData?.accessToken || "";
        const id = data?.authData?.id || "";
        if (!accessToken || !id) {
          stopAuthPoll();
          showAuthIdle();
          showToast("Вход отменён");
          return;
        }
        clearInterval(authPollTimer);
        authPollTimer = 0;
        const authData = provider === "google"
          ? { id_token: accessToken, id }
          : { access_token: accessToken, id };
        const userInfo = {
          name: data?.userInfo?.name || "Rave User",
          avatar: data?.userInfo?.avatar || "",
          email: data?.userInfo?.email || "",
        };
        await finalizeAuth(provider, authData, userInfo);
      } catch (err) {
        stopAuthPoll();
        showAuthIdle();
        showToast(`Ошибка входа: ${err.message}`);
      }
    }, 2000);
  }

  async function startMojoLogin(email) {
    if (!state.apiLive) {
      showToast("Вход по почте доступен только через Cloudflare Worker");
      return;
    }
    stopAuthPoll();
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
      showAuthPending(`Письмо отправлено на ${email}. Нажмите ссылку в письме, и вход завершится сам.`);
      const startedAt = Date.now();
      authPollTimer = setInterval(async () => {
        if (Date.now() - startedAt > 5 * 60 * 1000) {
          stopAuthPoll();
          showAuthIdle();
          showToast("Время ожидания ссылки истекло");
          return;
        }
        try {
          const stResp = await fetch(`/api/auth/mojo/status?state_id=${encodeURIComponent(data.stateId)}`);
          if (!stResp.ok) return;
          const st = await stResp.json();
          if (!st.authenticated) return;
          clearInterval(authPollTimer);
          authPollTimer = 0;
          await finalizeAuth("mojo", st.authData, st.userInfo);
        } catch (err) {
          stopAuthPoll();
          showAuthIdle();
          showToast(`Ошибка входа: ${err.message}`);
        }
      }, 2500);
    } catch (err) {
      showAuthIdle();
      showToast(`Email вход: ${err.message}`);
    }
  }

  $("btn-header-signin")?.addEventListener("click", () => switchView("auth"));
  $("btn-header-avatar").addEventListener("click", () => switchView("auth"));
  $("btn-auth-skip")?.addEventListener("click", () => {
    stopAuthPoll();
    try { sessionStorage.setItem("rave_web_guest", "1"); } catch { /* noop */ }
    switchView("lobby");
  });
  $("btn-auth-go-lobby")?.addEventListener("click", () => switchView("lobby"));
  $("btn-auth-cancel")?.addEventListener("click", showAuthIdle);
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
  $("create-search-form").addEventListener("submit", (e) => { e.preventDefault(); searchYouTube($("create-search-input").value); });

  $("btn-leave-room").addEventListener("click", () => {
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
  let skipWelcome = false;
  try { skipWelcome = sessionStorage.getItem("rave_web_guest") === "1"; } catch { /* noop */ }
  if (!state.session?.token && !skipWelcome) {
    switchView("auth");
  }
  checkEdgeHealth().then(() => loadRooms());
})();
