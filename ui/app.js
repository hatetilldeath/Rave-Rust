(() => {
  const $ = (id) => document.getElementById(id);
  const send = (msg) => {
    try {
      window.chrome.webview.postMessage(msg);
    } catch (e) {
      console.error('IPC send failed', e);
    }
  };

  const state = {
    auth: null,
    homeTab: 'rooms',
    friendsSubTab: 'friends',
    friends: [],
    friendRequests: [],
    userSearchResults: [],
    userSearchReqId: 0,
    ytSearchReqId: 0,
    ytSearchItems: [],
    ytSearchTarget: 'create',
    dmThreads: [],
    activeDmThreadId: null,
    dmMessages: [],
    lastDmSig: '',
    dmLastSeenByThread: {},
    dmUnreadCount: 0,
    activeChip: 'all',
    lobbySort: 'default',
    historyItems: [],
    historyLoading: false,
    historyError: null,
    blockedUsers: [],
    soundNotify: true,
    viewingProfileUid: null,
    micStream: null,
    rtcReqSeq: 0,
    rtcPending: new Map(),
    rtcPc: null,
    rtcProducerId: null,
    rtcRecvPc: null,
    rtcRecvTransportId: null,
    rtcRecvPromise: null,
    rtcConsumers: new Map(),
    voiceVolume: 1,
    ecoMode: false,
    favorites: [],
    friendsError: null,
    friendsLoading: false,
    friendsFilter: '',
    inviteOpen: false,
    creatingRoom: false,
    lobbyAmbientEnabled: true,
    hideMature: true,
    hideLocation: false,
    meshReqId: 0,
    sections: { invited: [], friends: [], local: [], public: [] },
    publicCursor: null,
    loadingMore: false,
    loadedAt: 0,
    collapsedSections: new Set(),
    meshMap: new Map(),
    meshError: null,
    loadingMeshes: false,
    filter: '',
    room: null,
    lastMeshId: '',
    lastVideoKey: '',
    lastMembersKey: '',
    lastYtState: '',
    lastYtPosMs: 0,
    lastYtSyncAt: 0,
    lastTypingSent: 0,
    typingStopTimer: null,
    replyTarget: null,
    serverSearchActive: false,
    lastRoomClockAt: 0,
    renderedChatIds: new Set(),
    lastMsgSender: null,
    lastMsgTs: 0,
    unseenCount: 0,
    chatVisible: true,
    membersOpen: false,
    lastAmbient: '',
  };

  const SECTION_META = [
    {
      key: 'invited',
      title: 'Приглашения',
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="14" rx="2.5"/><path d="M3.5 7l8.5 6 8.5-6"/></svg>',
    },
    {
      key: 'friends',
      title: 'Друзья',
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="9" cy="8" r="3.4"/><circle cx="16.5" cy="9.2" r="2.6"/><path d="M2.8 19.2c.7-3.4 3.1-5.2 6.2-5.2s5.5 1.8 6.2 5.2"/><path d="M15.2 14.2c2.5.1 4.4 1.5 5 4.2"/></svg>',
    },
    {
      key: 'local',
      title: 'Рядом',
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 21s6.5-5.6 6.5-10.4A6.5 6.5 0 0 0 5.5 10.6C5.5 15.4 12 21 12 21z"/><circle cx="12" cy="10.6" r="2.2"/></svg>',
    },
    {
      key: 'public',
      title: 'Публичные',
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5a13 13 0 0 1 0 17M12 3.5a13 13 0 0 0 0 17"/></svg>',
    },
  ];

  const CROWN_SVG = `<svg class="crown" viewBox="0 0 16 16" aria-hidden="true"><path d="M2 12l1-7 3.5 3L8 3.5 9.5 8 13 5l1 7H2z" fill="#ffc936"/></svg>`;
  const CHEVRON_SVG = `<svg class="section-chevron" viewBox="0 0 16 16" aria-hidden="true"><path d="M4 6l4 4 4-4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
  const ICO_MAIL = '<svg viewBox="-10 -10 120 120" fill="currentColor" aria-hidden="true"><path d="M10,0h80c5.5,0,10,4.4,10,9.9c0,0,0,0,0,0.1v90L80,80H10c-5.5,0-10-4.4-10-9.9c0,0,0,0,0-0.1V10 C0,4.5,4.4,0,10,0C10,0,10,0,10,0z M70,60h10V50H70V60z M70,45h10V35H70V45z M70,30h10V20H70V30z M35,60h25V50H35V60z M20,45h40V35 H20V45z M20,30h40V20H20V30z"/></svg>';
  const ICO_CLOSE = '<svg viewBox="-10 -10 120 120" fill="currentColor" aria-hidden="true"><path d="M98.1,87.2c2.7,2.7,2.4,7.3-0.6,10.3C96,99.1,94,100,91.8,100c-1.7,0-3.4-0.6-4.6-1.9L50,60.9L12.8,98.1 c-1.2,1.2-2.9,1.9-4.6,1.9C6,100,4,99.1,2.5,97.5c-3-3-3.3-7.6-0.6-10.3L39.1,50L1.9,12.8c-2.7-2.7-2.4-7.3,0.6-10.3 C4,0.9,6,0.1,8.2,0c1.7,0,3.4,0.6,4.6,1.9L50,39.1L87.2,1.9C88.4,0.7,90.1,0,91.8,0C94,0,96,0.9,97.5,2.5c3,3,3.3,7.6,0.6,10.3 L60.9,50L98.1,87.2z"/></svg>';
  const ICO_CROWN_SM = '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"><path d="M3 14.5l1.2-8 4 3.5L10 5l1.8 5 4-3.5 1.2 8H3z"/></svg>';
  const ICO_REPLY = '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M8 6L4 10l4 4"/><path d="M4.5 10H12a4 4 0 0 1 4 4v1"/></svg>';
  const ICO_COPY = '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="7.5" y="7.5" width="9" height="9" rx="1.8"/><path d="M4.5 12.5H4a1.5 1.5 0 0 1-1.5-1.5V4A1.5 1.5 0 0 1 4 2.5h7A1.5 1.5 0 0 1 12.5 4v.5"/></svg>';
  const ICO_BAN = '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><circle cx="10" cy="10" r="6.8"/><path d="M5.2 14.8l9.6-9.6"/></svg>';
  const ICO_STAR = '<svg viewBox="0 0 20 20" fill="currentColor" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"><path d="M10 2.6l2.25 4.56 5.03.73-3.64 3.55.86 5.01L10 14.08l-4.5 2.37.86-5.01-3.64-3.55 5.03-.73L10 2.6z"/></svg>';

  function loadFavorites() {
    try {
      const arr = JSON.parse(localStorage.getItem('rave_favorites_v1') || '[]');
      return Array.isArray(arr) ? arr.slice(0, 100) : [];
    } catch { return []; }
  }
  function saveFavorites() {
    try { localStorage.setItem('rave_favorites_v1', JSON.stringify(state.favorites.slice(0, 100))); } catch {}
  }
  state.favorites = loadFavorites();
  function favKeyForMesh(m) {
    return String(m.video_url || m.url || m.id || '');
  }
  function favEntryFromMesh(m) {
    return {
      key: favKeyForMesh(m),
      meshId: m.id || '',
      url: m.video_url || m.url || '',
      title: m.video_title || 'Комната Rave',
      author: m.video_author || '',
      provider: m.video_provider || '',
      thumbnail: m.video_thumbnail || '',
      duration_s: Number(m.video_duration_s || 0),
    };
  }
  function isFavKey(key) {
    return !!key && state.favorites.some((x) => x.key === key);
  }
  function toggleFavorite(entry) {
    if (!entry || !entry.key) return;
    const idx = state.favorites.findIndex((x) => x.key === entry.key);
    if (idx >= 0) {
      state.favorites.splice(idx, 1);
      showToast('Убрано из избранного', 'info');
    } else {
      state.favorites.unshift(entry);
      if (state.favorites.length > 100) state.favorites.length = 100;
      showToast('Добавлено в избранное', 'ok');
    }
    saveFavorites();
    renderLobby();
  }
  function renderFavoritesLobby() {
    const errEl = $('lobby-error');
    const sectionsEl = $('lobby-sections');
    const emptyEl = $('lobby-empty');
    $('lobby-loading-footer').classList.add('hidden');
    $('lobby-more-wrap').classList.add('hidden');
    errEl.classList.add('hidden');
    const q = state.filter.trim().toLowerCase();
    const items = state.favorites.filter((h) => !q
      || (h.title || '').toLowerCase().includes(q)
      || (h.author || '').toLowerCase().includes(q)
      || (h.provider || '').toLowerCase().includes(q));
    if (items.length === 0) {
      sectionsEl.innerHTML = '';
      emptyEl.textContent = 'Избранное пусто — нажмите ★ на любой карточке';
      emptyEl.classList.remove('hidden');
      return;
    }
    emptyEl.classList.add('hidden');
    const cards = items.map((h) => {
      const safeThumb = safeHttpUrl(h.thumbnail);
      const thumbHtml = safeThumb
        ? `<img class="card-thumb" src="${esc(safeThumb)}" alt="" loading="lazy" decoding="async" />`
        : `<div class="card-thumb-fallback">${PLAY_SVG_SM}</div>`;
      const rawA = (h.author || '').trim();
      const sub = [rawA && !/^-?\d{5,}$/.test(rawA) ? rawA : '', h.provider ? h.provider.toUpperCase() : ''].filter(Boolean).join(' · ') || 'Закладка';
      const actionHint = (h.meshId && state.meshMap.has(h.meshId))
        ? 'Активная комната — войти'
        : (parseYouTubeId(h.url) ? 'Создать комнату' : 'Открыть в браузере');
      return `<div class="room-card fav-card" role="button" tabindex="0" data-fav-url="${esc(h.url)}" data-fav-mesh-id="${esc(h.meshId || '')}">
        <div class="card-left">
          ${thumbHtml}
          <button type="button" class="history-del-btn" data-del-fav-key="${esc(h.key)}" title="Убрать из избранного" aria-label="Убрать из избранного">${ICO_CLOSE}</button>
          ${providerBadgeHtml(h.provider, false)}
          <div class="card-join-cue" aria-hidden="true">${PLAY_SVG_SM}</div>
        </div>
        <div class="card-right">
          <div class="card-title-box">
            <div class="card-title">${esc(h.title)}</div>
            <div class="card-meta-line">${esc(sub)}</div>
          </div>
          <div class="card-meta-line">${actionHint}</div>
        </div>
      </div>`;
    }).join('');
    sectionsEl.innerHTML = `<section data-section="favorites">
      <div class="lobby-section-header"><span>Избранное</span><span class="section-count">${items.length}</span></div>
      <div class="lobby-grid">${cards}</div>
    </section>`;
  }

  function stopRtcRecv() {
    if (state.rtcRecvPc) {
      try { state.rtcRecvPc.close(); } catch {}
      state.rtcRecvPc = null;
    }
    state.rtcRecvTransportId = null;
    state.rtcRecvPromise = null;
    state.rtcConsumers.forEach((el) => { try { el.remove(); } catch {} });
    state.rtcConsumers.clear();
    state.rtcPendingConsumerIds = [];
  }
  async function ensureRtcRecvTransport(consumerParams) {
    if (state.rtcRecvTransportId) return state.rtcRecvTransportId;
    if (state.rtcRecvPromise) return state.rtcRecvPromise;
    state.rtcRecvPromise = (async () => {
      const tr = await rtcRpc('createWebRtcTransport', {
        forceTcp: false,
        producing: false,
        consuming: true,
        sctpCapabilities: { numStreams: { OS: 1024, MIS: 1024 } },
      });
      if (!tr || !tr.id) throw new Error('Пустой recv transport');
      state.rtcRecvTransportId = tr.id;
      const pc = new RTCPeerConnection({ iceServers: [] });
      state.rtcRecvPc = pc;
      pc.ontrack = (ev) => {
        if (!ev.track || ev.track.kind !== 'audio') return;
        const bin = $('rtc-audio-bin');
        if (!bin) return;
        const audio = document.createElement('audio');
        audio.autoplay = true;
        audio.volume = state.voiceVolume;
        audio.srcObject = new MediaStream([ev.track]);
        bin.appendChild(audio);
        const cid = (state.rtcPendingConsumerIds && state.rtcPendingConsumerIds.shift()) || ev.track.id;
        state.rtcConsumers.set(String(cid), audio);
      };
      pc.addTransceiver('audio', { direction: 'recvonly' });
      const offer = await pc.createOffer({ offerToReceiveAudio: true });
      await pc.setLocalDescription(offer);
      await rtcRpc('connectWebRtcTransport', {
        transportId: tr.id,
        dtlsParameters: extractDtlsParamsFromSdp(offer.sdp),
      });
      await pc.setRemoteDescription({
        type: 'answer',
        sdp: buildMediasoupAnswerSdp(tr, offer.sdp, 'sendonly', consumerParams),
      });
      return tr.id;
    })().catch((e) => {
      state.rtcRecvPromise = null;
      throw e;
    });
    return state.rtcRecvPromise;
  }
  async function handleIncomingRtcConsumer(consumer) {
    if (!consumer || consumer.kind !== 'audio' || !consumer.id) return;
    if (!window.RTCPeerConnection || !state.room?.rtcReady) return;
    if (!state.rtcPendingConsumerIds) state.rtcPendingConsumerIds = [];
    state.rtcPendingConsumerIds.push(String(consumer.id));
    await ensureRtcRecvTransport(consumer.rtpParameters || null);
    await rtcRpc('resumeConsumer', { consumerId: consumer.id });
  }
  const ICON_PLAY = '<path d="M6.5 4.5l10 5.5-10 5.5z" fill="currentColor"/>';
  const ICON_PAUSE = '<rect x="5.5" y="4.5" width="3.5" height="11" rx="1" fill="currentColor"/><rect x="11" y="4.5" width="3.5" height="11" rx="1" fill="currentColor"/>';
  const PLAY_SVG_SM = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5 3.5l8 4.5-8 4.5z" fill="currentColor"/></svg>';
  const PAUSE_SVG_SM = '<svg viewBox="0 0 16 16" aria-hidden="true"><rect x="4" y="3.5" width="3" height="9" rx="0.8" fill="currentColor"/><rect x="9" y="3.5" width="3" height="9" rx="0.8" fill="currentColor"/></svg>';

  function providerBadgeHtml(provider, isLive) {
    if (isLive) return '<span class="card-provider live">LIVE</span>';
    const p = String(provider || '').toLowerCase();
    if (p.includes('youtube')) {
      return '<span class="card-provider icon-only" title="YouTube"><svg viewBox="0 0 24 18"><path fill="#fff" d="M23.5 2.8A3 3 0 0 0 21.4.7C19.5.2 12 .2 12 .2S4.5.2 2.6.7A3 3 0 0 0 .5 2.8 31 31 0 0 0 0 9a31 31 0 0 0 .5 6.2 3 3 0 0 0 2.1 2.1c1.9.5 9.4.5 9.4.5s7.5 0 9.4-.5a3 3 0 0 0 2.1-2.1A31 31 0 0 0 24 9a31 31 0 0 0-.5-6.2zM9.6 12.6V5.4L15.9 9l-6.3 3.6z"/></svg></span>';
    }
    if (p.includes('netflix')) {
      return '<span class="card-provider icon-only" title="Netflix"><svg viewBox="0 0 24 24"><path fill="#fff" d="M5 2h4l6 14.5V2h4v20h-4L9 7.5V22H5z"/></svg></span>';
    }
    if (p.includes('twitch')) {
      return '<span class="card-provider icon-only" title="Twitch"><svg viewBox="0 0 24 24"><path fill="#fff" d="M4 2L2 6v14h5v2h3l2-2h4l6-6V2zm16 11l-3 3h-5l-2 2v-2H6V4h14zM15 7h2v5h-2zm-4 0h2v5h-2z"/></svg></span>';
    }
    if (p.includes('drive')) {
      return '<span class="card-provider icon-only" title="Google Drive"><svg viewBox="0 0 24 24"><path fill="#fff" d="M8 2h8l6 10h-8zM2 12L8 2l4 7-6 10zm4 7l4-7h12l-4 7z"/></svg></span>';
    }
    if (p.includes('vimeo')) {
      return '<span class="card-provider icon-only" title="Vimeo"><svg viewBox="0 0 24 24"><path fill="#fff" d="M22 7.4c-.1 2.2-1.6 5.2-4.6 9-3.1 4-5.7 6-7.8 6-1.3 0-2.4-1.2-3.3-3.6L4.5 12c-.7-2.4-1.4-3.6-2.2-3.6-.2 0-.8.4-1.8 1.1L0 8.1c1.1-1 2.2-2 3.2-2.9 1.4-1.2 2.5-1.9 3.2-2 1.7-.2 2.7 1 3.1 3.5.4 2.7.7 4.4.9 5.1.5 2.2 1 3.3 1.6 3.3.5 0 1.2-.8 2.2-2.3s1.5-2.7 1.6-3.5c.1-1.3-.4-2-1.6-2-.6 0-1.1.1-1.7.4 1.1-3.7 3.3-5.5 6.4-5.4 2.3.1 3.4 1.6 3.1 4.5z"/></svg></span>';
    }
    if (p === 'vk' || p.includes('vkvideo') || p.includes('vk.')) {
      return '<span class="card-provider vk-word" title="VK Видео"><svg viewBox="0 0 24 24"><rect width="24" height="24" rx="6" fill="#fff"/><path fill="#141418" d="M12.8 16.2c-4.7 0-7.4-3.2-7.5-8.5h2.4c.1 3.9 1.8 5.5 3.1 5.9V7.7h2.2v3.3c1.3-.1 2.7-1.7 3.2-3.3h2.2c-.4 2-1.9 3.6-3 4.2 1.1.5 2.8 1.9 3.4 4.3h-2.5c-.5-1.7-1.8-3-3.5-3.2v3.2h-.2z"/></svg>Видео</span>';
    }
    if (p.includes('soundcloud')) {
      return '<span class="card-provider icon-only" title="SoundCloud"><svg viewBox="0 0 24 24"><path fill="#fff" d="M17.5 10.5c-.4 0-.8.1-1.1.2-.5-2.6-2.7-4.5-5.4-4.5-1.4 0-2.7.5-3.7 1.4v9.4h10.2c1.9 0 3.5-1.5 3.5-3.3s-1.6-3.2-3.5-3.2zM5.6 9.3c-.4 0-.7.3-.7.7v6.3c0 .4.3.7.7.7s.7-.3.7-.7V10c0-.4-.3-.7-.7-.7zm-2.1 1.6c-.4 0-.7.3-.7.7v4.7c0 .4.3.7.7.7s.7-.3.7-.7v-4.7c0-.4-.3-.7-.7-.7z"/></svg></span>';
    }
    if (p.includes('rutube')) {
      return '<span class="card-provider" title="Rutube">RUTUBE</span>';
    }
    if (!p) return '';
    return `<span class="card-provider">${esc(p.toUpperCase())}</span>`;
  }

  function formatRoomAge(createdAt) {
    if (!createdAt) return '';
    const ts = Date.parse(createdAt);
    if (!Number.isFinite(ts)) return '';
    const mins = Math.floor((Date.now() - ts) / 60_000);
    if (mins < 1) return 'Открыта только что';
    if (mins < 60) return `Открыта ${mins} мин`;
    const h = Math.floor(mins / 60);
    const m = mins % 60;
    return m > 0 ? `Открыта ${h} ч ${m} мин` : `Открыта ${h} ч`;
  }

  function loadCollapsedSections() {
    try {
      const arr = JSON.parse(localStorage.getItem('rave_collapsed_sections') || '[]');
      if (Array.isArray(arr)) state.collapsedSections = new Set(arr);
    } catch {}
  }
  function saveCollapsedSections() {
    try { localStorage.setItem('rave_collapsed_sections', JSON.stringify([...state.collapsedSections])); } catch {}
  }
  loadCollapsedSections();

  function esc(s) {
    return String(s ?? '').replace(/[&<>"']/g, (c) => ({
      '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;'
    }[c]));
  }

  function safeHttpUrl(raw) {
    if (!raw || typeof raw !== 'string') return null;
    try {
      const u = new URL(raw.trim());
      if (u.protocol !== 'https:' && u.protocol !== 'http:') return null;
      return u.href;
    } catch {
      return null;
    }
  }

  function parseYouTubeId(raw) {
    const safe = safeHttpUrl(raw);
    if (!safe) return null;
    try {
      const u = new URL(safe);
      const h = u.hostname.toLowerCase();
      let candidate = null;
      if (h === 'youtu.be') {
        candidate = u.pathname.slice(1).split('/')[0];
      } else if (h === 'youtube.com' || h.endsWith('.youtube.com')) {
        candidate = u.searchParams.get('v')
          || (u.pathname.match(/\/(?:embed|shorts|live)\/([a-zA-Z0-9_-]+)/) || [])[1]
          || null;
      }
      return candidate && /^[a-zA-Z0-9_-]{6,20}$/.test(candidate) ? candidate : null;
    } catch {
      return null;
    }
  }

  function avatarColor(seed) {
    const palette = ['#6f67b8', '#42879b', '#a15b87', '#528d7b', '#af7e63', '#526ea8'];
    let h = 2166136261;
    const s = String(seed || '?');
    for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
    return palette[Math.abs(h) % palette.length];
  }

  function avatarHtml(name, url, sizeClass = 'avatar-md', isLeader = false) {
    const letter = esc((name || '?').replace(/^@/, '').slice(0, 1).toUpperCase() || '?');
    const safeUrl = safeHttpUrl(url);
    const img = safeUrl ? `<img src="${esc(safeUrl)}" alt="" loading="lazy" decoding="async" />` : '';
    return `<span class="avatar-wrap"><span class="avatar ${sizeClass}" style="background:${avatarColor(name)}"><span class="avatar-fallback">${letter}</span>${img}</span>${isLeader ? CROWN_SVG : ''}</span>`;
  }

  function setSingleAvatar(el, label, rawUrl) {
    const letter = (label || 'R').replace(/^@/, '').slice(0, 1).toUpperCase() || 'R';
    const safeUrl = safeHttpUrl(rawUrl);
    el.style.background = avatarColor(label);
    el.innerHTML = `<span class="avatar-fallback">${esc(letter)}</span>${safeUrl ? `<img src="${esc(safeUrl)}" alt="" decoding="async" />` : ''}`;
  }

  function fmtTime(sec) {
    const s = Math.max(0, Math.floor(sec || 0));
    const h = Math.floor(s / 3600);
    const m = Math.floor((s % 3600) / 60);
    const r = s % 60;
    const p = (n) => String(n).padStart(2, '0');
    return h > 0 ? `${h}:${p(m)}:${p(r)}` : `${p(m)}:${p(r)}`;
  }

  function fmtClockNow() {
    const d = new Date();
    return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
  }

  // Delegated broken-image cleanup (strict CSP, zero inline onerror)
  document.addEventListener('error', (e) => {
    const t = e.target;
    if (t && t.tagName === 'IMG') t.remove();
  }, true);

  let toastTimer = null;
  function showToast(text, kind = 'info') {
    const el = $('toast');
    el.textContent = text;
    el.className = `toast ${kind}`;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.add('hidden'), 3200);
  }

  function setAmbient(rawUrl, lobbyMode = false) {
    const safe = safeHttpUrl(rawUrl) || '';
    const key = `${lobbyMode ? 'L' : 'R'}|${safe}`;
    if (key === state.lastAmbient) return;
    state.lastAmbient = key;
    const el = $('ambient');
    if (safe) {
      const cssSafe = safe.replace(/["\\]/g, (c) => `\\${c}`);
      el.style.backgroundImage = `url("${cssSafe}")`;
      el.classList.toggle('has-thumb', !lobbyMode);
      el.classList.toggle('lobby-tint', lobbyMode);
    } else {
      el.style.backgroundImage = '';
      el.classList.remove('has-thumb', 'lobby-tint');
    }
  }

  function markLastProvider(provider) {
    if (!provider) return;
    try { localStorage.setItem('rave_last_provider', provider); } catch {}
    syncLastProviderRing();
  }

  function syncLastProviderRing() {
    let last = '';
    try { last = localStorage.getItem('rave_last_provider') || ''; } catch {}
    document.querySelectorAll('.login-provider').forEach((el) => {
      const match = el.dataset.provider === last;
      el.querySelector('.provider-last-ring')?.classList.toggle('hidden', !match);
      el.querySelector('.provider-last-label')?.classList.toggle('hidden', !match);
    });
  }

  function resetAccountState() {
    state.sections = { invited: [], friends: [], local: [], public: [] };
    state.meshMap.clear();
    state.friends = [];
    state.friendRequests = [];
    state.userSearchResults = [];
    state.dmThreads = [];
    state.dmMessages = [];
    state.activeDmThreadId = null;
    state.lastDmSig = '';
    state.dmLastSeenByThread = {};
    state.dmUnreadCount = 0;
    state.historyItems = [];
    state.blockedUsers = [];
    state.publicCursor = null;
    state.filter = '';
    state.activeChip = 'all';
    state.homeTab = 'rooms';
    state.friendsSubTab = 'friends';
    updateDmUnreadBadge();
  }

  function renderAuth(a) {
    const wasSignedIn = !!state.auth?.signedIn;
    state.auth = a;
    if (!a.signedIn) {
      if (wasSignedIn) resetAccountState();
      $('view-login').classList.remove('hidden');
      $('view-app').classList.add('hidden');
      $('login-status').textContent = a.notice || '';
      $('btn-login-cancel').classList.toggle('hidden', !a.pending);
      $('btn-login-challenge').classList.toggle('hidden', !a.challengeUrl);
      $('btn-login-verify').classList.toggle('hidden', !a.challengeUrl);
      syncLastProviderRing();
      setAmbient('');
      return;
    }

    if (a.session?.provider) {
      const p = a.session.provider.toLowerCase();
      if (p.includes('google')) markLastProvider('google');
      else if (p.includes('facebook') || p === 'fb') markLastProvider('facebook');
      else if (p.includes('mojo') || p.includes('email')) markLastProvider('email');
    }

    $('view-login').classList.add('hidden');
    $('view-app').classList.remove('hidden');

    const s = a.session || {};
    const label = s.handle ? `@${s.handle.replace(/^@/, '')}` : (s.name || s.email || 'Rave');
    setSingleAvatar($('nav-avatar'), label, s.avatar);
    setSingleAvatar($('pop-avatar'), label, s.avatar);
    $('pop-name').textContent = s.name || label;
    $('pop-handle').textContent = label;
    $('pop-id').textContent = s.userId ? `ID ${s.userId}` : '';
    $('pop-notice').textContent = a.notice || '';
    setSingleAvatar($('set-avatar'), label, s.avatar);
    $('set-name').textContent = s.name || label;
    $('set-handle').textContent = label;
    $('set-id').textContent = s.userId ? `ID ${s.userId}` : '';
    if (document.activeElement !== $('set-edit-name')) $('set-edit-name').value = s.name || '';
    if (document.activeElement !== $('set-edit-handle')) $('set-edit-handle').value = s.handle || '';
    if (typeof s.isAgeVerified === 'boolean') {
      const hint = $('set-mature-hint');
      if (hint) {
        hint.textContent = s.isAgeVerified
          ? 'Возраст подтверждён — можно свободно включать 18+'
          : 'Для показа 18+ требуется подтверждение возраста в официальном Rave';
      }
    }
  }

  function fmtClockFromMs(tsMs) {
    if (!tsMs || !Number.isFinite(tsMs)) return '';
    const d = new Date(tsMs);
    return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
  }

  function linkifyEscaped(raw) {
    const s = String(raw ?? '');
    const re = /(https?:\/\/[^\s<>"']+)/gi;
    let out = '';
    let last = 0;
    let m;
    while ((m = re.exec(s)) !== null) {
      out += esc(s.slice(last, m.index));
      const safe = safeHttpUrl(m[1]);
      if (safe) {
        out += `<a class="msg-link" href="${esc(safe)}" data-ext-url="${esc(safe)}">${esc(m[1])}</a>`;
      } else {
        out += esc(m[1]);
      }
      last = m.index + m[0].length;
    }
    out += esc(s.slice(last));
    return out;
  }

  function playChime() {
    if (!state.soundNotify) return;
    try {
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) return;
      const ctx = new AC();
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = 'sine';
      osc.frequency.setValueAtTime(660, ctx.currentTime);
      osc.frequency.exponentialRampToValueAtTime(880, ctx.currentTime + 0.08);
      gain.gain.setValueAtTime(0.06, ctx.currentTime);
      gain.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + 0.22);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start();
      osc.stop(ctx.currentTime + 0.24);
      setTimeout(() => ctx.close().catch(() => {}), 300);
    } catch {}
  }

  function renderBlocked() {
    const list = $('blocked-list');
    const empty = $('blocked-empty');
    if (!list || !empty) return;
    const items = state.blockedUsers || [];
    empty.classList.toggle('hidden', items.length > 0);
    list.innerHTML = items.map((u) => `
      <div class="blocked-row">
        ${avatarHtml(u.name, u.avatar, 'avatar-sm', false)}
        <div class="friend-meta">
          <div class="friend-name">${esc(u.name)}</div>
          <div class="friend-sub">${u.handle ? `@${esc(u.handle.replace(/^@/, ''))}` : `ID ${esc(u.id)}`}</div>
        </div>
        <button type="button" class="pill-btn" data-unblock-uid="${esc(u.id)}">Разблокировать</button>
      </div>
    `).join('');
  }

  function openLightbox(rawUrl) {
    const safe = safeHttpUrl(rawUrl);
    if (!safe) return;
    const slot = $('media-lightbox-slot');
    slot.innerHTML = `<img src="${esc(safe)}" alt="" />`;
    $('media-lightbox').classList.remove('hidden');
  }
  function closeLightbox() {
    $('media-lightbox').classList.add('hidden');
    $('media-lightbox-slot').innerHTML = '';
  }

  function isHost(hostname, domain) {
    const h = hostname.toLowerCase();
    return h === domain || h.endsWith(`.${domain}`);
  }

  function parseVimeoId(raw) {
    const safe = safeHttpUrl(raw);
    if (!safe) return null;
    try {
      const u = new URL(safe);
      if (!isHost(u.hostname, 'vimeo.com')) return null;
      const m = u.pathname.match(/\/(\d{6,14})/);
      return m ? m[1] : null;
    } catch { return null; }
  }

  function parseVkVideoEmbed(raw) {
    const safe = safeHttpUrl(raw);
    if (!safe) return null;
    try {
      const u = new URL(safe);
      if (!isHost(u.hostname, 'vk.com') && !isHost(u.hostname, 'vkvideo.ru')) return null;
      if (u.pathname.includes('video_ext.php')) return safe;
      const m = safe.match(/video(-?\d+)_(\d+)/i);
      if (m) return `https://vk.com/video_ext.php?oid=${m[1]}&id=${m[2]}&hd=2`;
      return null;
    } catch { return null; }
  }

  function parseTwitchEmbed(raw) {
    const safe = safeHttpUrl(raw);
    if (!safe) return null;
    try {
      const u = new URL(safe);
      if (!isHost(u.hostname, 'twitch.tv')) return null;
      const segs = u.pathname.split('/').filter(Boolean);
      if (segs[0] === 'videos' && segs[1] && /^\d+$/.test(segs[1])) {
        return `https://player.twitch.tv/?video=${segs[1]}&parent=rave-rust.local`;
      }
      if (segs[0] && /^[a-zA-Z0-9_]{2,32}$/.test(segs[0]) && !['directory', 'settings', 'downloads'].includes(segs[0])) {
        return `https://player.twitch.tv/?channel=${encodeURIComponent(segs[0])}&parent=rave-rust.local`;
      }
      return null;
    } catch { return null; }
  }

  function parseSoundCloudUrl(raw) {
    const safe = safeHttpUrl(raw);
    if (!safe) return false;
    try {
      return isHost(new URL(safe).hostname, 'soundcloud.com');
    } catch { return false; }
  }

  function openUserProfile(uid, fallbackName, fallbackAvatar) {
    if (!uid) return;
    state.viewingProfileUid = Number(uid);
    setSingleAvatar($('upm-avatar'), fallbackName || 'R', fallbackAvatar || '');
    $('upm-name').textContent = fallbackName || `User ${uid}`;
    $('upm-handle').textContent = `ID ${uid}`;
    $('upm-country').textContent = '';
    $('upm-bio').textContent = 'Загрузка…';
    const isSelf = Number(uid) === Number(state.auth?.session?.userId);
    $('btn-upm-dm').classList.toggle('hidden', isSelf);
    $('btn-upm-block').classList.toggle('hidden', isSelf);
    $('user-profile-modal').classList.remove('hidden');
    send({ cmd: 'get_profile', userId: Number(uid) });
  }
  function closeUserProfile() {
    state.viewingProfileUid = null;
    $('user-profile-modal').classList.add('hidden');
  }

  function parseRutubeId(raw) {
    const safe = safeHttpUrl(raw);
    if (!safe) return null;
    try {
      const u = new URL(safe);
      if (!isHost(u.hostname, 'rutube.ru')) return null;
      const m = u.pathname.match(/\/(?:video|play\/embed)\/([a-zA-Z0-9_-]{10,48})/);
      return m ? m[1] : null;
    } catch { return null; }
  }

  function sortMeshes(items) {
    if (state.lobbySort === 'viewers') {
      return [...items].sort((a, b) => (b.users?.length || 0) - (a.users?.length || 0));
    }
    if (state.lobbySort === 'newest') {
      return [...items].sort((a, b) => (Date.parse(b.created_at || '') || 0) - (Date.parse(a.created_at || '') || 0));
    }
    return items;
  }

  function matchChip(m, chip) {
    if (!chip || chip === 'all') return true;
    if (chip === 'live') return !!m.is_live;
    const p = String(m.video_provider || '').toLowerCase();
    if (chip === 'youtube') return p.includes('youtube');
    if (chip === 'vk') return p === 'vk' || p.includes('vkvideo') || p.includes('vk.');
    if (chip === 'rutube') return p.includes('rutube');
    if (chip === 'twitch') return p.includes('twitch');
    if (chip === 'vimeo') return p.includes('vimeo');
    if (chip === 'soundcloud') return p.includes('soundcloud');
    return true;
  }

  function matchFilter(m, q) {
    if (!matchChip(m, state.activeChip)) return false;
    if (!q) return true;
    return (m.video_title || '').toLowerCase().includes(q)
      || (m.video_author || '').toLowerCase().includes(q)
      || (m.video_provider || '').toLowerCase().includes(q)
      || (m.id || '').toLowerCase().includes(q)
      || (m.users || []).some((u) => (u.name || '').toLowerCase().includes(q));
  }

  function renderCardHtml(m) {
    const playing = String(m.status || '').toLowerCase() === 'play';
    const title = m.video_title || m.url || `Комната ${m.id.slice(0, 8)}`;
    const dur = m.video_duration_s || 0;
    const elapsed = playing && state.loadedAt > 0 ? (Date.now() - state.loadedAt) / 1000 : 0;
    const pos = Math.min(dur || (m.position_s || 0) + elapsed, Math.max(0, (m.position_s || 0) + elapsed));
    const ratio = dur > 0 ? Math.max(0, Math.min(1, pos / dur)) : 0;
    const hideBar = ratio < 0.015;
    const allUsers = m.users || [];
    const showMax = allUsers.length === 5 ? 5 : 4;
    const visible = allUsers.slice(0, showMax);
    const extra = allUsers.length - visible.length;
    const safeThumb = safeHttpUrl(m.video_thumbnail);
    const thumbHtml = safeThumb
      ? `<img class="card-thumb" src="${esc(safeThumb)}" alt="" loading="lazy" decoding="async" />`
      : `<div class="card-thumb-fallback">${PLAY_SVG_SM}</div>`;
    const provHtml = providerBadgeHtml(m.video_provider, m.is_live);
    const timePill = m.is_live
      ? ''
      : (dur > 0 ? `<span class="card-thumb-time">${playing ? `${fmtTime(pos)} / ${fmtTime(dur)}` : fmtTime(dur)}</span>` : '');
    const metaBits = [];
    const rawAuthor = (m.video_author || '').trim();
    const cleanAuthor = rawAuthor && !/^-?\d{5,}$/.test(rawAuthor) ? rawAuthor : '';
    if (cleanAuthor) metaBits.push(cleanAuthor);
    else if (m.is_live) metaBits.push('LIVE');
    else if (m.video_provider) {
      const pv = String(m.video_provider).toLowerCase();
      metaBits.push(pv === 'vk' || pv.includes('vkvideo') ? 'VK Видео'
        : pv.includes('youtube') ? 'YouTube'
        : pv.includes('soundcloud') ? 'SoundCloud'
        : pv.includes('rutube') ? 'Rutube'
        : pv.includes('netflix') ? 'Netflix'
        : pv.includes('twitch') ? 'Twitch'
        : pv.includes('vimeo') ? 'Vimeo'
        : m.video_provider.charAt(0).toUpperCase() + m.video_provider.slice(1));
    }
    if (allUsers.length > 0) metaBits.push(`${allUsers.length} смотрят`);
    const avatarsHtml = visible.map((u) => {
      const safeAv = safeHttpUrl(u.avatar);
      const letter = esc((u.name || '?').replace(/^@/, '').slice(0, 1).toUpperCase() || '?');
      return `<div class="card-avatar-slot">
        <span class="avatar avatar-card" style="background:${avatarColor(u.name)}"><span class="avatar-fallback">${letter}</span>${safeAv ? `<img src="${esc(safeAv)}" alt="" loading="lazy" decoding="async" />` : ''}</span>
      </div>`;
    }).join('') + (extra > 0 ? `<div class="card-avatar-more">+${extra}</div>` : '');

    return `
      <div class="room-card" role="button" tabindex="0" data-id="${esc(m.id)}">
        <div class="card-left">
          ${thumbHtml}
          <button type="button" class="fav-btn${isFavKey(favKeyForMesh(m)) ? ' saved' : ''}" data-fav-json="${esc(JSON.stringify(favEntryFromMesh(m)))}" title="${isFavKey(favKeyForMesh(m)) ? 'Убрать из избранного' : 'В избранное'}" aria-label="Избранное">${ICO_STAR}</button>
          ${provHtml}
          ${timePill}
          <div class="card-join-cue" aria-hidden="true">${PLAY_SVG_SM}</div>
        </div>
        <div class="card-right">
          <div class="card-title-box">
            <div class="card-title">${esc(title)}</div>
            ${metaBits.length ? `<div class="card-meta-line">${esc(metaBits.join(' · '))}</div>` : ''}
          </div>
          <div class="card-avatars-row">${avatarsHtml}</div>
          <div class="card-progress-wrap ${playing ? '' : 'paused'}${hideBar ? ' empty' : ''}">
            <div class="card-progress-fill" style="--progress:${ratio.toFixed(3)}"></div>
          </div>
        </div>
      </div>
    `;
  }

  function renderHistoryLobby() {
    const errEl = $('lobby-error');
    const sectionsEl = $('lobby-sections');
    const emptyEl = $('lobby-empty');
    const footerEl = $('lobby-loading-footer');
    const moreWrap = $('lobby-more-wrap');
    moreWrap.classList.add('hidden');
    if (state.historyError) {
      errEl.textContent = state.historyError;
      errEl.classList.remove('hidden');
    } else {
      errEl.classList.add('hidden');
    }
    if (state.historyLoading) {
      emptyEl.classList.add('hidden');
      footerEl.classList.remove('hidden');
      sectionsEl.innerHTML = `<section>
        <div class="lobby-section-header"><span>История просмотров</span></div>
        <div class="lobby-grid">${Array.from({ length: 6 }, () => '<div class="skeleton" aria-hidden="true"></div>').join('')}</div>
      </section>`;
      return;
    }
    footerEl.classList.add('hidden');
    const q = state.filter.trim().toLowerCase();
    const items = (state.historyItems || []).filter((h) => !q
      || (h.title || '').toLowerCase().includes(q)
      || (h.author || '').toLowerCase().includes(q)
      || (h.provider || '').toLowerCase().includes(q));
    if (items.length === 0) {
      sectionsEl.innerHTML = '';
      emptyEl.textContent = 'История просмотров пуста';
      emptyEl.classList.remove('hidden');
      return;
    }
    emptyEl.classList.add('hidden');
    const cards = items.map((h) => {
      const safeThumb = safeHttpUrl(h.thumbnail);
      const thumbHtml = safeThumb
        ? `<img class="card-thumb" src="${esc(safeThumb)}" alt="" loading="lazy" decoding="async" />`
        : `<div class="card-thumb-fallback">${PLAY_SVG_SM}</div>`;
      const ratio = h.duration_s > 0 ? Math.max(0, Math.min(1, (h.resume_s || 0) / h.duration_s)) : 0;
      const timePill = h.duration_s > 0
        ? `<span class="card-thumb-time">${h.resume_s > 0 ? `${fmtTime(h.resume_s)} / ${fmtTime(h.duration_s)}` : fmtTime(h.duration_s)}</span>`
        : '';
      const sub = [h.author, h.provider ? h.provider.toUpperCase() : ''].filter(Boolean).join(' · ') || 'Недавнее видео';
      return `<div class="room-card history-card" role="button" tabindex="0" data-history-url="${esc(h.url)}" data-history-provider="${esc(h.provider || '')}">
        <div class="card-left">
          ${thumbHtml}
          <button type="button" class="history-del-btn" data-del-history-id="${esc(h.id)}" title="Удалить из истории" aria-label="Удалить из истории">${ICO_CLOSE}</button>
          ${providerBadgeHtml(h.provider, false)}
          ${timePill}
          <div class="card-join-cue" aria-hidden="true">${PLAY_SVG_SM}</div>
        </div>
        <div class="card-right">
          <div class="card-title-box">
            <div class="card-title">${esc(h.title)}</div>
            <div class="card-meta-line">${esc(sub)}</div>
          </div>
          <div class="card-meta-line">${parseYouTubeId(h.url) ? 'Нажмите, чтобы создать комнату' : 'Открыть в браузере'}</div>
          <div class="card-progress-wrap${ratio < 0.015 ? ' empty' : ''}">
            <div class="card-progress-fill" style="--progress:${ratio.toFixed(3)}"></div>
          </div>
        </div>
      </div>`;
    }).join('');
    sectionsEl.innerHTML = `<section data-section="history">
      <div class="lobby-section-header"><span>История просмотров</span><span class="section-count">${items.length}</span><button type="button" id="btn-clear-history" class="history-clear-btn" data-confirm="0">Очистить</button></div>
      <div class="lobby-grid">${cards}</div>
    </section>`;
  }

  function renderLobby() {
    if (state.activeChip === 'history') {
      renderHistoryLobby();
      return;
    }
    if (state.activeChip === 'fav') {
      renderFavoritesLobby();
      return;
    }
    const errEl = $('lobby-error');
    if (state.meshError) {
      errEl.textContent = state.meshError;
      errEl.classList.remove('hidden');
    } else {
      errEl.classList.add('hidden');
    }

    const sectionsEl = $('lobby-sections');
    const emptyEl = $('lobby-empty');
    const footerEl = $('lobby-loading-footer');
    const moreWrap = $('lobby-more-wrap');
    emptyEl.textContent = 'Комнаты не найдены';

    if (state.loadingMeshes) {
      $('btn-refresh').classList.add('spin');
      emptyEl.classList.add('hidden');
      moreWrap.classList.add('hidden');
      footerEl.classList.remove('hidden');
      sectionsEl.innerHTML = `<section>
        <div class="lobby-section-header">${SECTION_META[3].icon}<span>Публичные</span></div>
        <div class="lobby-grid">${Array.from({ length: 6 }, () => '<div class="skeleton" aria-hidden="true"></div>').join('')}</div>
      </section>`;
      return;
    }

    $('btn-refresh').classList.remove('spin');
    footerEl.classList.add('hidden');

    const q = state.filter.trim().toLowerCase();
    let totalShown = 0;
    const html = SECTION_META.map((sec) => {
      const items = sortMeshes((state.sections[sec.key] || []).filter((m) => matchFilter(m, q)));
      if (items.length === 0) return '';
      totalShown += items.length;
      const collapsed = state.collapsedSections.has(sec.key);
      return `<section data-section="${sec.key}" class="${collapsed ? 'collapsed' : ''}">
        <button type="button" class="lobby-section-header" data-toggle-section="${sec.key}" aria-expanded="${collapsed ? 'false' : 'true'}">
          ${sec.icon}<span>${sec.title}</span><span class="section-count">${items.length}</span>${CHEVRON_SVG}
        </button>
        <div class="lobby-grid">${items.map(renderCardHtml).join('')}</div>
      </section>`;
    }).join('');

    sectionsEl.innerHTML = html;
    emptyEl.classList.toggle('hidden', totalShown > 0);
    moreWrap.classList.toggle('hidden', !state.publicCursor || !!q || state.collapsedSections.has('public'));
    $('btn-load-more').disabled = state.loadingMore;
    $('btn-load-more').textContent = state.loadingMore ? 'Загрузка…' : 'Загрузить ещё';
  }

  function requestAllMeshes(silent = false) {
    state.meshReqId += 1;
    state.loadingMore = false;
    if (!silent) {
      state.loadingMeshes = true;
      state.meshError = null;
      renderLobby();
    }
    send({ cmd: 'list_all_meshes', reqId: state.meshReqId });
  }

  // Hover MeshThumbTooltip
  const tooltip = $('mesh-tooltip');
  let ttTimer = null;
  let ttActiveId = '';
  function showTooltipFor(card, clientX, clientY) {
    const m = state.meshMap.get(card.dataset.id);
    if (!m) return;
    ttActiveId = m.id;
    const playing = String(m.status || '').toLowerCase() === 'play';
    const dur = m.video_duration_s || 0;
    const pos = Math.min(dur || m.position_s || 0, Math.max(0, m.position_s || 0));
    const ratio = dur > 0 ? Math.max(0, Math.min(1, pos / dur)) : (playing ? 0.35 : 0);

    $('tt-title').textContent = m.video_title || m.url || `Комната ${m.id.slice(0, 8)}`;
    const bits = [];
    if (m.video_author) bits.push(m.video_author);
    if (m.is_live) bits.push('LIVE');
    else if (m.video_provider) bits.push(m.video_provider.toUpperCase());
    $('tt-author').textContent = bits.join(' • ');
    $('tt-state-ico').innerHTML = playing ? PLAY_SVG_SM : PAUSE_SVG_SM;
    $('tt-time').textContent = dur > 0 ? `${fmtTime(pos)} / ${fmtTime(dur)}` : (playing ? 'Воспроизведение' : 'Пауза');
    $('tt-track').classList.toggle('paused', !playing);
    $('tt-fill').style.setProperty('--progress', ratio.toFixed(3));
    const users = m.users || [];
    const count = users.length;
    if (count > 0) {
      const names = users.slice(0, 3).map((u) => u.name).filter(Boolean);
      const rest = count - names.length;
      const tail = rest > 0 ? ` и ещё ${rest}` : '';
      $('tt-watching').textContent = names.length ? `${count} смотрят · ${names.join(', ')}${tail}` : `${count} смотрят`;
    } else {
      $('tt-watching').textContent = '0 смотрят';
    }
    const ageStr = formatRoomAge(m.created_at);
    $('tt-age-row').classList.toggle('hidden', !ageStr);
    $('tt-age').textContent = ageStr;

    tooltip.classList.remove('hidden');
    const tw = tooltip.offsetWidth || 320;
    const th = tooltip.offsetHeight || 110;
    const x = Math.min(window.innerWidth - tw - 12, Math.max(12, clientX + 14));
    const y = Math.min(window.innerHeight - th - 12, Math.max(12, clientY + 14));
    tooltip.style.left = `${x}px`;
    tooltip.style.top = `${y}px`;
  }
  function hideTooltip() {
    clearTimeout(ttTimer);
    ttActiveId = '';
    tooltip.classList.add('hidden');
  }

  function setReplyTarget(target) {
    state.replyTarget = target;
    const bar = $('chat-reply-bar');
    if (!target) {
      bar.classList.add('hidden');
      return;
    }
    $('chat-reply-bar-author').textContent = `Ответ: ${target.name}`;
    $('chat-reply-bar-text').textContent = target.text;
    bar.classList.remove('hidden');
    $('chat-input').focus();
  }

  function loadRoomDraft(meshId) {
    if (!meshId) return '';
    try { return localStorage.getItem(`rave_draft_${meshId}`) || ''; } catch { return ''; }
  }
  function saveRoomDraft(meshId, text) {
    if (!meshId) return;
    try {
      if (text) localStorage.setItem(`rave_draft_${meshId}`, text);
      else localStorage.removeItem(`rave_draft_${meshId}`);
    } catch {}
  }

  function renderTyping(names) {
    const el = $('room-typing');
    const arr = Array.isArray(names) ? names.filter(Boolean) : [];
    if (arr.length === 0) {
      el.classList.add('hidden');
      el.textContent = '';
      return;
    }
    el.textContent = arr.length === 1
      ? `${arr[0]} печатает…`
      : arr.length === 2
        ? `${arr[0]} и ${arr[1]} печатают…`
        : `${arr[0]} и ещё ${arr.length - 1} печатают…`;
    el.classList.remove('hidden');
  }

  function syncActivePlayer(play, posMs) {
    const stage = $('video-stage');
    const direct = stage.querySelector('#direct-video');
    const stateKey = play ? 'play' : 'pause';
    const stateChanged = state.lastYtState !== stateKey;
    const now = Date.now();
    const expectedPosMs = state.lastYtState === 'play' && state.lastYtSyncAt
      ? state.lastYtPosMs + Math.max(0, now - state.lastYtSyncAt)
      : state.lastYtPosMs;
    const seekNeeded = Math.abs((posMs || 0) - expectedPosMs) > 6000;
    const sec = Math.floor((posMs || 0) / 1000);

    if (direct) {
      if (stateChanged) {
        state.lastYtState = stateKey;
        if (play) direct.play().catch(() => {});
        else direct.pause();
      }
      const curMs = Number.isFinite(direct.currentTime) ? direct.currentTime * 1000 : expectedPosMs;
      if (Math.abs((posMs || 0) - curMs) > 4000 && Number.isFinite(direct.duration) && direct.duration > 0) {
        try { direct.currentTime = Math.min(direct.duration, (posMs || 0) / 1000); } catch {}
      }
      state.lastYtPosMs = posMs || 0;
      state.lastYtSyncAt = now;
      return;
    }

    const iframe = stage.querySelector('iframe');
    if (!iframe || !iframe.contentWindow) return;
    const src = iframe.getAttribute('src') || '';
    const cw = iframe.contentWindow;

    if (src.includes('youtube.com/embed/')) {
      if (stateChanged) {
        state.lastYtState = stateKey;
        try { cw.postMessage(JSON.stringify({ event: 'command', func: play ? 'playVideo' : 'pauseVideo', args: [] }), 'https://www.youtube.com'); } catch {}
      }
      if (seekNeeded) {
        try { cw.postMessage(JSON.stringify({ event: 'command', func: 'seekTo', args: [sec, true] }), 'https://www.youtube.com'); } catch {}
      }
    } else if (src.includes('vk.com/video_ext.php') || src.includes('vkvideo.ru/video_ext.php')) {
      if (stateChanged) {
        state.lastYtState = stateKey;
        try { cw.postMessage(JSON.stringify({ type: 'vk-video-player', method: play ? 'play' : 'pause' }), '*'); } catch {}
      }
      if (seekNeeded) {
        try { cw.postMessage(JSON.stringify({ type: 'vk-video-player', method: 'seek', time: sec }), '*'); } catch {}
      }
    } else if (src.includes('player.vimeo.com/video/')) {
      if (stateChanged) {
        state.lastYtState = stateKey;
        try { cw.postMessage(JSON.stringify({ method: play ? 'play' : 'pause' }), 'https://player.vimeo.com'); } catch {}
      }
      if (seekNeeded) {
        try { cw.postMessage(JSON.stringify({ method: 'setCurrentTime', value: sec }), 'https://player.vimeo.com'); } catch {}
      }
    } else if (src.includes('w.soundcloud.com/player/')) {
      if (stateChanged) {
        state.lastYtState = stateKey;
        try { cw.postMessage(JSON.stringify({ method: play ? 'play' : 'pause' }), 'https://w.soundcloud.com'); } catch {}
      }
      if (seekNeeded) {
        try { cw.postMessage(JSON.stringify({ method: 'seekTo', value: Math.max(0, posMs || 0) }), 'https://w.soundcloud.com'); } catch {}
      }
    }
    state.lastYtPosMs = posMs || 0;
    state.lastYtSyncAt = now;
  }

  function updateRoomClock(posMs, durMs, play, rtt) {
    const posS = (posMs || 0) / 1000;
    const durS = (durMs || 0) / 1000;
    $('player-time').textContent = `${fmtTime(posS)} / ${fmtTime(durS)}`;
    const ratio = durS > 0 ? Math.max(0, Math.min(1, posS / durS)) : 0;
    $('player-seek-fill').style.setProperty('--progress', ratio.toFixed(4));
    $('player-thumb').style.setProperty('--progress', ratio.toFixed(4));
    const rttEl = $('player-rtt');
    if (rtt > 0) {
      rttEl.textContent = `${rtt} мс`;
      rttEl.classList.remove('hidden');
    } else {
      rttEl.classList.add('hidden');
    }
    const ico = $('ico-play');
    const wanted = play ? ICON_PAUSE : ICON_PLAY;
    if (ico.dataset.state !== (play ? 'p' : 's')) {
      ico.dataset.state = play ? 'p' : 's';
      ico.innerHTML = wanted;
    }
    $('player-overlay').classList.toggle('pinned', !play);
  }

  function setHomeTab(tab) {
    state.homeTab = tab;
    const isFriends = tab === 'friends';
    const isSettings = tab === 'settings';
    const isRooms = !isFriends && !isSettings;
    const inRoom = !!state.room?.active;
    $('stage-lobby').classList.toggle('hidden', inRoom || !isRooms);
    $('stage-friends').classList.toggle('hidden', inRoom || !isFriends);
    $('stage-settings').classList.toggle('hidden', inRoom || !isSettings);
    $('btn-nav-rooms').classList.toggle('selected', isRooms);
    $('btn-nav-rooms').setAttribute('aria-pressed', isRooms ? 'true' : 'false');
    $('btn-nav-friends').classList.toggle('selected', isFriends);
    $('btn-nav-friends').setAttribute('aria-pressed', isFriends ? 'true' : 'false');
    $('btn-nav-settings').classList.toggle('selected', isSettings);
    $('btn-nav-settings').setAttribute('aria-pressed', isSettings ? 'true' : 'false');
    if (isFriends && !state.friendsLoading) {
      requestFriends();
    }
    if (isSettings) {
      send({ cmd: 'check_age_verification' });
      send({ cmd: 'list_blocked' });
    }
  }

  function requestFriends() {
    state.friendsLoading = true;
    state.friendsError = null;
    $('btn-friends-refresh').classList.add('spin');
    send({ cmd: 'list_friends' });
  }

  function findActiveMeshForUser(userId) {
    for (const k of ['invited', 'friends', 'local', 'public']) {
      for (const m of (state.sections[k] || [])) {
        if ((m.users || []).some((u) => Number(u.user_id) === Number(userId))) {
          return m;
        }
      }
    }
    return null;
  }

  function updateFriendsBadge() {
    const fBadge = $('nav-friends-badge');
    if (!fBadge) return;
    const total = (state.sections.friends || []).length + state.friendRequests.length;
    fBadge.textContent = String(total);
    fBadge.classList.toggle('hidden', total === 0);
  }

  function renderInvitePanel() {
    const listEl = $('room-invite-list');
    const emptyEl = $('room-invite-empty');
    if (!listEl || !emptyEl) return;
    const items = state.friends;
    emptyEl.classList.toggle('hidden', items.length > 0 || state.friendsLoading);
    if (items.length === 0 && state.friendsLoading) {
      listEl.innerHTML = '<div class="invite-empty">Загрузка…</div>';
      return;
    }
    listEl.innerHTML = items.map((f) => {
      const dotCls = f.in_rave ? 'in-rave' : (f.is_online ? 'online' : '');
      const sub = f.in_rave ? 'В комнате' : (f.is_online ? 'Онлайн' : (f.handle ? `@${f.handle.replace(/^@/, '')}` : 'Оффлайн'));
      return `
        <div class="invite-row">
          <div class="friend-av-wrap">
            ${avatarHtml(f.name, f.avatar, 'avatar-sm', false)}
            <span class="friend-dot ${dotCls}"></span>
          </div>
          <div class="friend-meta">
            <div class="friend-name">${esc(f.name)}</div>
            <div class="friend-sub">${esc(sub)}</div>
          </div>
          <button type="button" class="invite-btn" data-invite-uid="${esc(f.id)}">Позвать</button>
        </div>
      `;
    }).join('');
  }

  function renderFriends() {
    $('btn-friends-refresh').classList.remove('spin');
    const errEl = $('friends-error');
    if (state.friendsError) {
      errEl.textContent = state.friendsError;
      errEl.classList.remove('hidden');
    } else {
      errEl.classList.add('hidden');
    }

    // Incoming friend requests
    const reqSec = $('friends-requests-section');
    const reqs = state.friendRequests || [];
    reqSec.classList.toggle('hidden', reqs.length === 0);
    $('friends-requests-count').textContent = String(reqs.length);
    $('friends-requests-list').innerHTML = reqs.map((f) => {
      const sub = f.handle ? `@${f.handle.replace(/^@/, '')}` : (f.country ? f.country.toUpperCase() : 'Хочет добавить вас');
      return `
        <div class="friend-card" data-req-uid="${esc(f.id)}">
          <div class="friend-av-wrap">
            ${avatarHtml(f.name, f.avatar, 'avatar-md', false)}
          </div>
          <div class="friend-meta">
            <div class="friend-name">${esc(f.name)}</div>
            <div class="friend-sub">${esc(sub)}</div>
          </div>
          <div class="friend-req-actions">
            <button type="button" class="friend-act-btn accept" data-friend-act="accept" data-uid="${esc(f.id)}">Принять</button>
            <button type="button" class="friend-icon-btn danger" data-friend-act="decline" data-uid="${esc(f.id)}" title="Отклонить" aria-label="Отклонить заявку">${ICO_CLOSE}</button>
          </div>
        </div>
      `;
    }).join('');

    // Global user search results
    const searchSec = $('friends-search-section');
    const qTrim = state.friendsFilter.trim();
    const myId = state.auth?.session?.userId;
    const friendIds = new Set(state.friends.map((x) => Number(x.id)));
    const reqIds = new Set((state.friendRequests || []).map((x) => Number(x.id)));
    const hits = qTrim.length >= 2
      ? (state.userSearchResults || []).filter((u) => Number(u.id) !== Number(myId) && !friendIds.has(Number(u.id)) && !reqIds.has(Number(u.id)))
      : [];
    searchSec.classList.toggle('hidden', hits.length === 0);
    $('friends-search-count').textContent = String(hits.length);
    $('friends-search-list').innerHTML = hits.map((f) => {
      const sub = f.handle ? `@${f.handle.replace(/^@/, '')}` : (f.country ? f.country.toUpperCase() : 'Пользователь Rave');
      return `
        <div class="friend-card">
          <div class="friend-av-wrap">
            ${avatarHtml(f.name, f.avatar, 'avatar-md', false)}
          </div>
          <div class="friend-meta">
            <div class="friend-name">${esc(f.name)}</div>
            <div class="friend-sub">${esc(sub)}</div>
          </div>
          <button type="button" class="friend-act-btn accept" data-add-uid="${esc(f.id)}">Добавить</button>
        </div>
      `;
    }).join('');

    const q = state.friendsFilter.trim().toLowerCase();
    const list = state.friends.filter((f) => {
      if (!q) return true;
      return (f.name || '').toLowerCase().includes(q)
        || (f.handle || '').toLowerCase().includes(q)
        || (f.country || '').toLowerCase().includes(q);
    });
    const onlineCount = list.filter((f) => f.is_online || f.in_rave).length;
    $('friends-count').textContent = onlineCount > 0 ? `${list.length} · ${onlineCount} онлайн` : String(list.length);
    const root = $('friends-list');
    $('friends-empty').classList.toggle('hidden', list.length > 0 || state.friendsLoading);
    root.innerHTML = list.map((f) => {
      const activeMesh = findActiveMeshForUser(f.id);
      const joinable = !!activeMesh;
      const dotCls = (f.in_rave || joinable) ? 'in-rave' : (f.is_online ? 'online' : '');
      const statusText = (f.in_rave || joinable) ? 'В комнате' : (f.is_online ? 'Онлайн' : 'Оффлайн');
      const subBits = [];
      if (joinable && activeMesh.video_title) {
        subBits.push(activeMesh.video_title);
      } else {
        if (f.handle) subBits.push(`@${f.handle.replace(/^@/, '')}`);
        if (f.country) subBits.push(f.country.toUpperCase());
      }
      const badge = joinable
        ? `<span class="friend-badge join">Смотреть →</span>`
        : (f.in_rave
          ? `<span class="friend-badge">В Rave</span>`
          : (f.is_online ? `<span class="friend-badge online">Онлайн</span>` : ''));
      return `
        <div class="friend-card${joinable ? ' joinable' : ''}"${joinable ? ` role="button" tabindex="0" data-mesh-id="${esc(activeMesh.id)}"` : ''} data-fid="${esc(f.id)}">
          <button type="button" class="friend-av-btn" data-profile-uid="${esc(f.id)}" data-profile-name="${esc(f.name)}" data-profile-av="${esc(f.avatar || '')}" title="Открыть профиль" aria-label="Открыть профиль">
            <div class="friend-av-wrap${(f.in_rave || joinable) ? ' in-rave-ring' : ''}">
              ${avatarHtml(f.name, f.avatar, 'avatar-md', false)}
              <span class="friend-dot ${dotCls}" title="${statusText}"></span>
            </div>
          </button>
          <div class="friend-meta">
            <div class="friend-name">${esc(f.name)}</div>
            <div class="friend-sub">${esc(subBits.join(' · ') || statusText)}</div>
          </div>
          ${badge}
          <div class="friend-card-actions">
            <button type="button" class="friend-icon-btn" data-dm-uid="${esc(f.id)}" title="Написать сообщение" aria-label="Написать сообщение">${ICO_MAIL}</button>
            <button type="button" class="friend-icon-btn danger" data-unfriend-uid="${esc(f.id)}" title="Удалить из друзей" aria-label="Удалить из друзей">${ICO_CLOSE}</button>
          </div>
        </div>
      `;
    }).join('');
    updateFriendsBadge();
    if (state.inviteOpen) renderInvitePanel();
  }

  function renderRoom(r) {
    state.room = r;
    const active = !!r && !!r.active;
    hideTooltip();
    $('stage-lobby').classList.toggle('hidden', active || state.homeTab !== 'rooms');
    $('stage-friends').classList.toggle('hidden', active || state.homeTab !== 'friends');
    $('stage-settings').classList.toggle('hidden', active || state.homeTab !== 'settings');
    $('stage-room').classList.toggle('hidden', !active);
    $('nav-home-row').classList.toggle('hidden', active);
    $('nav-room-row').classList.toggle('hidden', !active);

    if (!active || (state.lastMeshId && r.meshId !== state.lastMeshId)) {
      document.body.classList.remove('room-fullscreen');
      state.lastMeshId = '';
      state.lastVideoKey = '';
      state.lastYtState = '';
      state.lastYtPosMs = 0;
      state.lastYtSyncAt = 0;
      state.lastMembersKey = '';
      state.renderedChatIds.clear();
      state.lastMsgSender = null;
      state.lastMsgTs = 0;
      state.unseenCount = 0;
      renderTyping([]);
      $('emoji-popover').classList.add('hidden');
      setReplyTarget(null);
      stopLocalMic();
      stopRtcRecv();
      state.rtcPending.forEach((p) => { clearTimeout(p.timer); p.reject(new Error('room left')); });
      state.rtcPending.clear();
      $('room-invite-panel').classList.add('hidden');
      $('btn-room-invite').setAttribute('aria-expanded', 'false');
      $('create-room-popover').classList.add('hidden');
      $('btn-create-room').setAttribute('aria-expanded', 'false');
      $('room-settings-panel').classList.add('hidden');
      $('btn-room-settings').setAttribute('aria-expanded', 'false');
      $('room-queue-panel').classList.add('hidden');
      $('btn-room-queue').setAttribute('aria-expanded', 'false');
      state.inviteOpen = false;
      $('btn-chat-unseen').classList.add('hidden');
      $('video-stage').innerHTML = '';
      $('room-chat-list').innerHTML = '';
      if (!active) {
        const firstThumb = state.lobbyAmbientEnabled
          ? ((state.sections.friends[0] || state.sections.public[0] || {}).video_thumbnail || '')
          : '';
        setAmbient(firstThumb, true);
        return;
      }
    }
    const isNewMesh = r.meshId !== state.lastMeshId;
    state.lastMeshId = r.meshId || '';

    setAmbient(r.videoThumbnail || '', false);
    $('room-nav-title').textContent = r.videoTitle || `Комната ${(r.meshId || '').slice(0, 8)}`;
    const pill = $('room-nav-pill');
    pill.textContent = r.status || '—';
    pill.className = `status-pill ${r.statusKind || 'connecting'}`;

    const safeVideoUrl = safeHttpUrl(r.videoUrl);
    const ytId = parseYouTubeId(safeVideoUrl);
    const isDirect = safeVideoUrl && /\.(mp4|webm|m4v)(\?|$)/i.test(safeVideoUrl);
    const videoKey = `${r.meshId}|${safeVideoUrl || ''}`;
    if (videoKey !== state.lastVideoKey) {
      state.lastVideoKey = videoKey;
      setReplyTarget(null);
      if (isNewMesh) $('chat-input').value = loadRoomDraft(r.meshId);
      const stage = $('video-stage');
      const overlay = $('video-overlay');
      if (ytId) {
        const startSec = Math.floor((r.posMs || 0) / 1000);
        const originParam = encodeURIComponent(location.origin);
        state.lastYtState = r.play ? 'play' : 'pause';
        state.lastYtPosMs = r.posMs || 0;
        state.lastYtSyncAt = Date.now();
        stage.innerHTML = `<iframe src="https://www.youtube.com/embed/${encodeURIComponent(ytId)}?start=${startSec}&autoplay=${r.play ? 1 : 0}&rel=0&enablejsapi=1&origin=${originParam}" referrerpolicy="strict-origin-when-cross-origin" allow="autoplay; encrypted-media; fullscreen; picture-in-picture" allowfullscreen></iframe>`;
        overlay.classList.add('hidden');
      } else if (parseVimeoId(safeVideoUrl)) {
        const vid = parseVimeoId(safeVideoUrl);
        stage.innerHTML = `<iframe src="https://player.vimeo.com/video/${encodeURIComponent(vid)}?autoplay=${r.play ? 1 : 0}" allow="autoplay; fullscreen; picture-in-picture" allowfullscreen></iframe>`;
        overlay.classList.add('hidden');
      } else if (parseRutubeId(safeVideoUrl)) {
        const rid = parseRutubeId(safeVideoUrl);
        stage.innerHTML = `<iframe src="https://rutube.ru/play/embed/${encodeURIComponent(rid)}" allow="autoplay; fullscreen" allowfullscreen></iframe>`;
        overlay.classList.add('hidden');
      } else if (parseVkVideoEmbed(safeVideoUrl)) {
        const vkUrl = new URL(parseVkVideoEmbed(safeVideoUrl));
        vkUrl.searchParams.set('autoplay', r.play ? '1' : '0');
        vkUrl.searchParams.set('js_api', '1');
        state.lastYtState = r.play ? 'play' : 'pause';
        state.lastYtPosMs = r.posMs || 0;
        state.lastYtSyncAt = Date.now();
        stage.innerHTML = `<iframe src="${esc(vkUrl.toString())}" allow="autoplay; encrypted-media; fullscreen; picture-in-picture" allowfullscreen></iframe>`;
        overlay.classList.add('hidden');
      } else if (parseTwitchEmbed(safeVideoUrl)) {
        const twUrl = new URL(parseTwitchEmbed(safeVideoUrl));
        twUrl.searchParams.set('autoplay', r.play ? 'true' : 'false');
        stage.innerHTML = `<iframe src="${esc(twUrl.toString())}" allow="autoplay; fullscreen" allowfullscreen></iframe>`;
        overlay.classList.add('hidden');
      } else if (parseSoundCloudUrl(safeVideoUrl)) {
        stage.innerHTML = `<iframe src="https://w.soundcloud.com/player/?url=${encodeURIComponent(safeVideoUrl)}&auto_play=${r.play ? 'true' : 'false'}&visual=true" allow="autoplay"></iframe>`;
        overlay.classList.add('hidden');
      } else if (isDirect) {
        stage.innerHTML = `<video id="direct-video" src="${esc(safeVideoUrl)}" controls autoplay></video>`;
        overlay.classList.add('hidden');
      } else {
        stage.innerHTML = '';
        $('vo-provider').textContent = (r.videoProvider || 'RAVE').toUpperCase();
        $('vo-title').textContent = r.videoTitle || 'Комната синхронизирована';
        $('vo-sub').textContent = safeVideoUrl
          ? 'Этот источник нельзя встроить напрямую — откройте в браузере, чат и участники активны.'
          : 'Чат и список участников комнаты активны.';
        $('btn-vo-open').classList.toggle('hidden', !safeVideoUrl);
        overlay.classList.remove('hidden');
      }
    }

    state.lastRoomClockAt = Date.now();
    updateRoomClock(r.posMs, r.durMs, r.play, r.rtt || 0);
    syncActivePlayer(r.play, r.posMs || 0);
    renderTyping(r.typing || []);
    const isHost = r.role === 'host';
    $('btn-play').disabled = !isHost || r.statusKind !== 'connected';
    $('player-thumb').classList.toggle('host', isHost);
    $('btn-room-settings').classList.toggle('hidden', !isHost);

    // Live Mercury SFU readiness indicator on mic button
    const micBtn = $('btn-room-mic');
    if (micBtn) {
      const codecN = Number(r.rtcCodecCount || 0);
      micBtn.classList.toggle('mic-sfu-ready', Boolean(r.rtcReady));
      micBtn.title = r.rtcReady
        ? `Микрофон (SFU готов · ${codecN} кодеков)`
        : 'Микрофон (локальный тест WebRTC · ожидание SFU)';
    }

    // Members
    const members = r.members || [];
    const leaderIds = new Set(members.filter((u) => u.host).map((u) => u.id));
    const myUid = state.auth?.session?.userId;
    const membersKey = `${isHost ? 1 : 0}|` + members.map((u) => `${u.id}:${u.host ? 1 : 0}:${u.name}:${u.avatar || ''}`).join('|');
    if (membersKey !== state.lastMembersKey) {
      state.lastMembersKey = membersKey;
      $('room-avatar-stack').innerHTML = members.slice(0, 4)
        .map((u) => avatarHtml(u.name, u.avatar, 'avatar-md', u.host)).join('');
      $('room-member-count').textContent = `${members.length} в комнате`;
      $('room-members-panel').innerHTML = members.map((u) => {
        const isSelf = Number(u.id) === Number(myUid);
        const canMod = isHost && !isSelf;
        const actions = [];
        if (u.host && !canMod) actions.push('<span class="member-role">Лидер</span>');
        if (canMod) {
          actions.push(`<button type="button" class="friend-icon-btn" data-promote-uid="${esc(u.id)}" title="Передать лидерство" aria-label="Передать лидерство">${ICO_CROWN_SM}</button>`);
          actions.push(`<button type="button" class="friend-icon-btn danger" data-kick-uid="${esc(u.id)}" title="Исключить" aria-label="Исключить из комнаты">${ICO_CLOSE}</button>`);
        }
        if (!isSelf) {
          actions.push(`<button type="button" class="friend-icon-btn danger" data-block-uid="${esc(u.id)}" data-confirm="0" title="Заблокировать" aria-label="Заблокировать пользователя">${ICO_BAN}</button>`);
        }
        return `
        <div class="member-row">
          <button type="button" class="member-prof-btn" data-profile-uid="${esc(u.id)}" data-profile-name="${esc(u.name)}" data-profile-av="${esc(u.avatar || '')}" title="Открыть профиль">
            ${avatarHtml(u.name, u.avatar, 'avatar-md', u.host)}
            <span>${esc(u.name)}</span>
          </button>
          <div class="member-actions">${actions.join('')}</div>
        </div>
      `;
      }).join('');
    }

    // Incremental flat chat rows with consecutive grouping + hover timestamp + unseen counter
    const chat = r.chat || [];
    $('room-chat-empty').classList.toggle('hidden', chat.length > 0);
    const listEl = $('room-chat-list');
    const scrollEl = $('room-chat-scroll');
    const myId = state.auth?.session?.userId;
    const nearBottom = scrollEl.scrollHeight - scrollEl.scrollTop - scrollEl.clientHeight < 64;
    let appended = 0;

    if (chat.length === 0 && listEl.childElementCount > 0) {
      listEl.innerHTML = '';
      state.renderedChatIds.clear();
      state.lastMsgSender = null;
      state.lastMsgTs = 0;
    } else {
      const nowMs = Date.now();
      for (const c of chat) {
        if (state.renderedChatIds.has(c.id)) continue;
        state.renderedChatIds.add(c.id);
        const own = myId != null && c.from === myId;
        const grouped = state.lastMsgSender === c.from && (nowMs - state.lastMsgTs) < 120_000;
        state.lastMsgSender = c.from;
        state.lastMsgTs = nowMs;

        const div = document.createElement('div');
        div.className = `chat-msg${own ? ' own' : ''}${grouped ? ' group-cont' : ''}`;
        const replyHtml = c.replyText
          ? `<div class="chat-reply-quote">${esc(c.replyText)}</div>`
          : '';
        const safeMedia = safeHttpUrl(c.mediaUrl);
        const mediaHtml = safeMedia
          ? `<img class="chat-media-img" src="${esc(safeMedia)}" alt="" loading="lazy" decoding="async" />`
          : '';
        const textHtml = c.text ? `<div class="chat-msg-text">${linkifyEscaped(c.text)}</div>` : '';
        const canReply = !!c.extId && !!c.text;
        const actionsHtml = `<div class="chat-msg-actions">
          <button type="button" class="chat-act-btn chat-rx-btn" data-rx-msg="${esc(c.extId || c.id)}" data-rx-emoji="👍" title="Нравится">👍</button>
          <button type="button" class="chat-act-btn chat-rx-btn" data-rx-msg="${esc(c.extId || c.id)}" data-rx-emoji="❤️" title="Люблю">❤️</button>
          <button type="button" class="chat-act-btn chat-rx-btn" data-rx-msg="${esc(c.extId || c.id)}" data-rx-emoji="😂" title="Смешно">😂</button>
          ${canReply ? `<button type="button" class="chat-act-btn" data-reply-ext="${esc(c.extId)}" data-reply-name="${esc(c.name)}" data-reply-text="${esc(c.text)}" title="Ответить" aria-label="Ответить">${ICO_REPLY}</button>` : ''}
          ${c.text ? `<button type="button" class="chat-act-btn" data-copy-text="${esc(c.text)}" title="Копировать" aria-label="Копировать">${ICO_COPY}</button>` : ''}
        </div>`;
        div.dataset.msgKey = String(c.extId || c.id);
        div.innerHTML = `
          ${actionsHtml}
          <div class="chat-avatar-lane">${grouped ? '' : avatarHtml(c.name, c.avatar, 'avatar-md', leaderIds.has(c.from))}</div>
          <div class="chat-msg-body">
            <div class="chat-msg-head">
              <span class="chat-msg-name">${esc(c.name)}</span>
              <span class="chat-time">${fmtClockNow()}</span>
            </div>
            ${replyHtml}${textHtml}${mediaHtml}
          </div>
        `;
        listEl.appendChild(div);
        appended += 1;
      }
      while (listEl.childElementCount > 200) {
        listEl.firstElementChild.remove();
      }
    }

    if (appended > 0) {
      if (nearBottom) {
        scrollEl.scrollTop = scrollEl.scrollHeight;
        state.unseenCount = 0;
        $('btn-chat-unseen').classList.add('hidden');
      } else {
        state.unseenCount += appended;
        $('chat-unseen-count').textContent = String(state.unseenCount);
        $('btn-chat-unseen').classList.remove('hidden');
      }
    }

    const noteEl = $('room-chat-note');
    if (r.unconfirmedChat > 0) {
      noteEl.textContent = `Не подтверждено сообщений: ${r.unconfirmedChat}`;
      noteEl.classList.remove('hidden');
    } else if (r.pendingChat > 0) {
      noteEl.textContent = `Отправка: ${r.pendingChat}…`;
      noteEl.classList.remove('hidden');
    } else {
      noteEl.classList.add('hidden');
    }
    updateChatSendBtn();
  }

  function updateChatSendBtn() {
    const canSend = !!state.room?.chatAccepting && $('chat-input').value.trim().length > 0;
    $('btn-chat-send').disabled = !canSend;
  }

  function handleEvent(evt) {
    if (!evt || !evt.type) return;
    if (evt.type === 'env') {
      document.body.classList.toggle('acrylic', !!evt.acrylic);
      document.body.classList.toggle('no-acrylic', !evt.acrylic);
      const autoChk = $('chk-autostart');
      if (autoChk && typeof evt.autostart === 'boolean') {
        autoChk.checked = evt.autostart;
        try { localStorage.setItem('rave_autostart', evt.autostart ? '1' : '0'); } catch {}
      }
    } else if (evt.type === 'auth') {
      const wasSignedIn = !!state.auth?.signedIn;
      renderAuth(evt);
      if (evt.signedIn && !wasSignedIn) {
        requestAllMeshes();
        if (state.pendingMeshLink) {
          const link = state.pendingMeshLink;
          state.pendingMeshLink = null;
          send({ cmd: 'join_mesh', id: link });
        }
      }
    } else if (evt.type === 'meshesAll') {
      if (evt.reqId && evt.reqId !== state.meshReqId) return;
      state.loadingMeshes = false;
      state.loadingMore = false;
      let appendedPublic = [];
      if (evt.append) {
        const seen = new Set(state.sections.public.map((m) => m.id));
        for (const m of (evt.public || [])) {
          if (!seen.has(m.id)) {
            state.sections.public.push(m);
            state.meshMap.set(m.id, m);
            appendedPublic.push(m);
          }
        }
      } else {
        state.loadedAt = Date.now();
        state.sections = {
          invited: evt.invited || [],
          friends: evt.friends || [],
          local: evt.local || [],
          public: evt.public || [],
        };
        state.meshMap.clear();
        for (const k of ['invited', 'friends', 'local', 'public']) {
          for (const m of state.sections[k]) state.meshMap.set(m.id, m);
        }
      }
      if (evt.append && appendedPublic.length === 0) {
        state.publicCursor = null;
      } else {
        state.publicCursor = evt.publicCursor || null;
      }
      state.meshError = evt.error || null;
      updateFriendsBadge();

      // Flicker-free incremental append when Load More returns new public rooms
      const pubGrid = $('lobby-sections').querySelector('section[data-section="public"] .lobby-grid');
      if (evt.append && state.activeChip !== 'history' && state.activeChip !== 'fav' && pubGrid) {
        const q = state.filter.trim().toLowerCase();
        const filteredNew = appendedPublic.filter((m) => matchFilter(m, q));
        if (filteredNew.length > 0) {
          pubGrid.insertAdjacentHTML('beforeend', filteredNew.map(renderCardHtml).join(''));
        }
        const cntEl = $('lobby-sections').querySelector('section[data-section="public"] .section-count');
        if (cntEl) cntEl.textContent = String(state.sections.public.filter((m) => matchFilter(m, q)).length);
        $('lobby-more-wrap').classList.toggle('hidden', !state.publicCursor || !!q || state.collapsedSections.has('public'));
        $('btn-load-more').disabled = false;
        $('btn-load-more').textContent = 'Загрузить ещё';
      } else {
        renderLobby();
      }
      if (!state.room?.active) {
        const firstThumb = state.lobbyAmbientEnabled
          ? ((state.sections.friends[0] || state.sections.public[0] || {}).video_thumbnail || '')
          : '';
        setAmbient(firstThumb, true);
      }
      if (state.homeTab === 'friends') renderFriends();
    } else if (evt.type === 'history') {
      state.historyLoading = false;
      state.historyItems = evt.items || [];
      state.historyError = evt.error || null;
      if (state.activeChip === 'history') renderLobby();
    } else if (evt.type === 'blocked') {
      state.blockedUsers = evt.items || [];
      renderBlocked();
    } else if (evt.type === 'profileData') {
      if (Number(evt.userId) !== Number(state.viewingProfileUid)) return;
      if (!evt.ok) {
        $('upm-bio').textContent = evt.error || 'Не удалось загрузить профиль.';
        return;
      }
      const p = evt.profile || {};
      const name = p.displayName || p.name || $('upm-name').textContent;
      const handle = p.handle ? `@${String(p.handle).replace(/^@/, '')}` : `ID ${evt.userId}`;
      const av = p.displayAvatar || p.avatars?.large || p.avatars?.medium || p.avatars?.small || p.avatar || '';
      setSingleAvatar($('upm-avatar'), name, av);
      $('upm-name').textContent = name;
      $('upm-handle').textContent = handle;
      $('upm-country').textContent = p.country ? String(p.country).toUpperCase() : '';
      $('upm-bio').textContent = p.bio || p.about || 'Нет описания профиля';
    } else if (evt.type === 'unblocked') {
      if (evt.ok) {
        state.blockedUsers = state.blockedUsers.filter((u) => Number(u.id) !== Number(evt.userId));
        renderBlocked();
      }
    } else if (evt.type === 'friends') {
      state.friendsLoading = false;
      state.friends = evt.items || [];
      state.friendRequests = evt.requests || [];
      state.friendsError = evt.error || null;
      renderFriends();
    } else if (evt.type === 'friendsRefresh') {
      requestFriends();
    } else if (evt.type === 'userSearch') {
      if (evt.reqId && evt.reqId !== state.userSearchReqId) return;
      state.userSearchResults = evt.items || [];
      renderFriends();
    } else if (evt.type === 'createRoomDone') {
      state.creatingRoom = false;
      $('btn-create-room-submit').disabled = false;
      $('btn-create-room-submit').textContent = 'Создать';
      if (evt.ok) {
        $('create-room-popover').classList.add('hidden');
        $('btn-create-room').setAttribute('aria-expanded', 'false');
        $('create-room-url').value = '';
        $('yt-search-results').classList.add('hidden');
        $('yt-search-results').innerHTML = '';
      }
    } else if (evt.type === 'ytSearch') {
      if (evt.reqId && evt.reqId !== state.ytSearchReqId) return;
      state.ytSearchItems = evt.items || [];
      if (state.ytSearchTarget === 'queue') renderQueueYtSearch();
      else renderYtSearch();
    } else if (evt.type === 'dmThreads') {
      const incoming = evt.items || [];
      const hadPrev = Object.keys(state.dmLastSeenByThread).length > 0;
      let newUnread = false;
      for (const t of incoming) {
        const key = String(t.thread_id || '');
        const sig = `${t.last_ts_ms || 0}:${t.last_text || ''}`;
        if (hadPrev && state.dmLastSeenByThread[key] !== undefined && state.dmLastSeenByThread[key] !== sig) {
          const viewing = state.homeTab === 'friends' && state.friendsSubTab === 'dm' && state.activeDmThreadId === key && !state.room?.active;
          if (!viewing && t.last_text) {
            state.dmUnreadCount += 1;
            newUnread = true;
          }
        }
        state.dmLastSeenByThread[key] = sig;
      }
      if (newUnread && state.soundNotify) playChime();
      if (newUnread && document.hidden) {
        send({ cmd: 'notify_tray', title: 'Rave-Rust', body: 'Новое личное сообщение' });
      }
      state.dmThreads = incoming;
      if (evt.error) showToast(evt.error, 'err');
      updateDmUnreadBadge();
      renderDmThreads();
    } else if (evt.type === 'dmOpened') {
      if (evt.error) { showToast(evt.error, 'err'); return; }
      if (evt.thread) {
        const exists = state.dmThreads.some((t) => t.thread_id === evt.thread.thread_id);
        if (!exists) state.dmThreads.unshift(evt.thread);
        state.activeDmThreadId = evt.thread.thread_id;
        state.dmMessages = evt.messages || [];
        state.lastDmSig = state.dmMessages.map((m) => `${m.id}:${m.ts_ms || 0}:${m.text.length}:${m.media_url || ''}`).join('|');
        setFriendsSubTab('dm');
        renderDmThreads();
        renderDmChat();
      }
    } else if (evt.type === 'dmMessages') {
      if (evt.threadId !== state.activeDmThreadId) return;
      const incoming = evt.messages || [];
      const sig = incoming.map((m) => `${m.id}:${m.ts_ms || 0}:${m.text.length}:${m.media_url || ''}`).join('|');
      if (sig === state.lastDmSig) return;
      const prevLen = state.dmMessages.length;
      state.lastDmSig = sig;
      state.dmMessages = incoming;
      if (prevLen > 0 && incoming.length > prevLen && Number(incoming[incoming.length - 1].from) !== Number(state.auth?.session?.userId)) {
        playChime();
      }
      renderDmChat();
    } else if (evt.type === 'dmSent') {
      if (evt.error) { showToast(evt.error, 'err'); return; }
      if (evt.message && evt.threadId === state.activeDmThreadId) {
        state.dmMessages.push(evt.message);
        state.lastDmSig = state.dmMessages.map((m) => `${m.id}:${m.ts_ms || 0}:${m.text.length}:${m.media_url || ''}`).join('|');
        state.dmLastSeenByThread[String(evt.threadId)] = `${evt.message.ts_ms || 0}:${evt.message.text || ''}`;
        if ($('dm-send-input').value.trim() === (evt.message.text || '').trim()) {
          $('dm-send-input').value = '';
          saveDmDraft(evt.threadId, '');
        }
        renderDmChat();
      }
    } else if (evt.type === 'rtcConsumer') {
      handleIncomingRtcConsumer(evt.consumer).catch((err) => console.warn('RTC consumer:', err));
    } else if (evt.type === 'rtcConsumerEvent') {
      const cid = evt.data && evt.data.consumerId;
      if (cid) {
        const el = state.rtcConsumers.get(String(cid));
        if (evt.method === 'consumerClosed' && el) {
          el.remove();
          state.rtcConsumers.delete(String(cid));
        } else if (evt.method === 'consumerPaused' && el) {
          el.muted = true;
        } else if (evt.method === 'consumerResumed' && el) {
          el.muted = false;
        }
      }
    } else if (evt.type === 'rtcResponse') {
      const p = state.rtcPending.get(Number(evt.reqId));
      if (p) {
        state.rtcPending.delete(Number(evt.reqId));
        clearTimeout(p.timer);
        if (evt.ok) p.resolve(evt.data);
        else p.reject(new Error(evt.error || 'Mercury RTC error'));
      }
    } else if (evt.type === 'updateCheck') {
      const btn = $('btn-check-updates');
      if (btn) { btn.disabled = false; btn.textContent = 'Проверить'; }
      const txt = $('update-status-text');
      if (txt) txt.textContent = evt.message || 'Готово';
      const openBtn = $('btn-open-releases');
      if (openBtn) {
        const showOpen = evt.status === 'available' || evt.status === 'private';
        openBtn.classList.toggle('hidden', !showOpen);
        openBtn.dataset.url = evt.url || 'https://github.com/hatetilldeath/Rave-Rust/releases';
        openBtn.dataset.downloadUrl = evt.downloadUrl || '';
        openBtn.textContent = evt.downloadUrl ? 'Скачать и обновить' : 'Открыть';
      }
      if (evt.status === 'available') showToast(evt.message, 'ok');
      else if (evt.status === 'upToDate') showToast(evt.message, 'info');
    } else if (evt.type === 'updateDownloaded') {
      const relBtn = $('btn-open-releases');
      if (relBtn) { relBtn.disabled = false; relBtn.textContent = 'Открыть'; }
      showToast(evt.message || 'Готово', evt.ok ? 'ok' : 'info');
      if (!evt.ok && evt.fallbackUrl) send({ cmd: 'open_external', url: evt.fallbackUrl });
    } else if (evt.type === 'maturityUpdated') {
      if (evt.ok) {
        state.hideMature = !!evt.hideMature;
        try { localStorage.setItem('rave_hide_mature', state.hideMature ? '1' : '0'); } catch {}
        $('chk-allow-mature').checked = !state.hideMature;
        showToast(state.hideMature ? 'Контент 18+ скрыт' : 'Контент 18+ включён', 'ok');
        requestAllMeshes(true);
      } else {
        $('chk-allow-mature').checked = !state.hideMature;
        showToast(evt.error || 'Не удалось обновить настройку 18+', 'err');
      }
    } else if (evt.type === 'ageVerification') {
      const hint = $('set-mature-hint');
      if (hint) {
        hint.textContent = evt.verified
          ? 'Возраст подтверждён — можно свободно включать 18+'
          : (evt.error ? 'Статус проверки возраста недоступен' : 'Требуется подтверждение возраста в официальном Rave для 18+');
      }
    } else if (evt.type === 'room') {
      renderRoom(evt);
    } else if (evt.type === 'roomTime') {
      if (state.room?.active) {
        state.room.posMs = evt.posMs;
        state.room.durMs = evt.durMs;
        state.room.play = evt.play;
        state.room.rtt = evt.rtt;
        state.lastRoomClockAt = Date.now();
        updateRoomClock(evt.posMs, evt.durMs, evt.play, evt.rtt);
        if (Array.isArray(evt.typing)) renderTyping(evt.typing);
      }
    } else if (evt.type === 'openMeshLink') {
      if (evt.link) {
        if (state.auth?.signedIn) send({ cmd: 'join_mesh', id: evt.link });
        else state.pendingMeshLink = evt.link;
      }
    } else if (evt.type === 'toast') {
      showToast(evt.text, evt.kind || 'info');
    }
  }

  if (window.chrome && window.chrome.webview) {
    window.chrome.webview.addEventListener('message', (e) => {
      const data = typeof e.data === 'string' ? JSON.parse(e.data) : e.data;
      handleEvent(data);
    });
  }
  window.__raveEvent = handleEvent;

  // Delegated Lobby grid events + MeshThumbTooltip
  const sectionsRoot = $('lobby-sections');
  sectionsRoot.addEventListener('click', (e) => {
    const hdr = e.target.closest('[data-toggle-section]');
    if (hdr) {
      const key = hdr.dataset.toggleSection;
      if (state.collapsedSections.has(key)) state.collapsedSections.delete(key);
      else state.collapsedSections.add(key);
      saveCollapsedSections();
      renderLobby();
      return;
    }
    const favBtn = e.target.closest('[data-fav-json]');
    if (favBtn) {
      e.stopPropagation();
      try { toggleFavorite(JSON.parse(favBtn.dataset.favJson)); } catch {}
      return;
    }
    const delFav = e.target.closest('[data-del-fav-key]');
    if (delFav) {
      e.stopPropagation();
      state.favorites = state.favorites.filter((x) => x.key !== delFav.dataset.delFavKey);
      saveFavorites();
      renderLobby();
      showToast('Удалено из избранного', 'info');
      return;
    }
    const favCard = e.target.closest('.fav-card');
    if (favCard) {
      const url = favCard.dataset.favUrl || '';
      const mid = favCard.dataset.favMeshId || '';
      if (mid && state.meshMap.has(mid)) {
        send({ cmd: 'join_mesh', id: mid, meta: state.meshMap.get(mid) });
      } else if (url && parseYouTubeId(url)) {
        if (!state.creatingRoom) {
          state.creatingRoom = true;
          showToast('Создаём комнату из избранного…', 'info');
          send({ cmd: 'create_youtube_room', url });
        }
      } else if (url) {
        send({ cmd: 'open_external', url });
      }
      return;
    }
    const clearH = e.target.closest('#btn-clear-history');
    if (clearH) {
      e.stopPropagation();
      if (clearH.dataset.confirm !== '1') {
        clearH.dataset.confirm = '1';
        clearH.textContent = 'Точно очистить?';
        clearH.classList.add('confirming');
        setTimeout(() => {
          if (clearH.isConnected && clearH.dataset.confirm === '1') {
            clearH.dataset.confirm = '0';
            clearH.textContent = 'Очистить';
            clearH.classList.remove('confirming');
          }
        }, 3500);
        return;
      }
      const ids = (state.historyItems || []).map((x) => String(x.id)).filter(Boolean);
      state.historyItems = [];
      renderLobby();
      if (ids.length) send({ cmd: 'clear_history', ids });
      return;
    }
    const delH = e.target.closest('[data-del-history-id]');
    if (delH) {
      e.stopPropagation();
      const hid = delH.dataset.delHistoryId;
      state.historyItems = state.historyItems.filter((x) => String(x.id) !== String(hid));
      renderLobby();
      send({ cmd: 'delete_history', id: hid });
      return;
    }
    const hCard = e.target.closest('.history-card');
    if (hCard) {
      const url = hCard.dataset.historyUrl;
      if (url && parseYouTubeId(url)) {
        if (!state.creatingRoom) {
          state.creatingRoom = true;
          showToast('Создаём комнату из истории…', 'info');
          send({ cmd: 'create_youtube_room', url });
        }
      } else if (url) {
        send({ cmd: 'open_external', url });
      }
      return;
    }
    const card = e.target.closest('.room-card');
    if (!card) return;
    const mesh = state.meshMap.get(card.dataset.id);
    if (mesh) send({ cmd: 'join_mesh', id: mesh.id, meta: mesh });
  });
  $('lobby-chips').addEventListener('click', (e) => {
    const chip = e.target.closest('.chip');
    if (!chip) return;
    const clicked = chip.dataset.chip || 'all';
    state.activeChip = (state.activeChip === clicked && clicked !== 'all') ? 'all' : clicked;
    const shelf = $('lobby-chips');
    if (shelf) shelf.classList.toggle('has-filter', state.activeChip !== 'all');
    document.querySelectorAll('#lobby-chips .chip').forEach((el) => {
      const active = el.dataset.chip === state.activeChip;
      el.classList.toggle('active', active);
      el.setAttribute('aria-selected', active ? 'true' : 'false');
    });
    if (state.activeChip === 'history') {
      state.historyLoading = true;
      state.historyError = null;
      send({ cmd: 'list_history' });
    }
    renderLobby();
  });
  $('btn-load-more').addEventListener('click', () => {
    if (!state.publicCursor || state.loadingMore) return;
    state.loadingMore = true;
    state.meshReqId += 1;
    $('btn-load-more').disabled = true;
    $('btn-load-more').textContent = 'Загрузка…';
    send({ cmd: 'load_more_public', cursor: state.publicCursor, reqId: state.meshReqId });
  });
  $('lobby-sort').addEventListener('change', (e) => {
    state.lobbySort = e.target.value || 'default';
    renderLobby();
  });
  $('btn-scroll-top').addEventListener('click', () => {
    $('stage-lobby').scrollTo({ top: 0, behavior: 'smooth' });
  });

  // Smooth infinite scroll in Lobby + Back-to-top button
  $('stage-lobby').addEventListener('scroll', () => {
    hideTooltip();
    const sc = $('stage-lobby');
    $('btn-scroll-top').classList.toggle('hidden', sc.scrollTop < 420);
    if (state.activeChip === 'history' || state.activeChip === 'fav' || !state.publicCursor || state.loadingMore || state.loadingMeshes || state.filter.trim()) return;
    if (sc.scrollHeight - sc.scrollTop - sc.clientHeight < 260) {
      state.loadingMore = true;
      state.meshReqId += 1;
      $('btn-load-more').disabled = true;
      $('btn-load-more').textContent = 'Загрузка…';
      send({ cmd: 'load_more_public', cursor: state.publicCursor, reqId: state.meshReqId });
    }
  }, { passive: true });
  // Global delegated link click + media lightbox
  document.addEventListener('click', (e) => {
    const link = e.target.closest('a[data-ext-url]');
    if (link) {
      e.preventDefault();
      send({ cmd: 'open_external', url: link.dataset.extUrl });
      return;
    }
    const profBtn = e.target.closest('[data-profile-uid]');
    if (profBtn) {
      e.preventDefault();
      e.stopPropagation();
      openUserProfile(profBtn.dataset.profileUid, profBtn.dataset.profileName, profBtn.dataset.profileAv);
      return;
    }
    const img = e.target.closest('.chat-media-img');
    if (img && img.src) {
      openLightbox(img.src);
    }
  });
  $('btn-lightbox-close').addEventListener('click', closeLightbox);
  $('media-lightbox').addEventListener('click', (e) => {
    if (e.target === $('media-lightbox')) closeLightbox();
  });
  $('btn-upm-close').addEventListener('click', closeUserProfile);
  $('user-profile-modal').addEventListener('click', (e) => {
    if (e.target === $('user-profile-modal')) closeUserProfile();
  });
  $('btn-upm-dm').addEventListener('click', () => {
    const uid = state.viewingProfileUid;
    closeUserProfile();
    if (uid) send({ cmd: 'open_dm', userId: uid });
  });
  $('btn-upm-block').addEventListener('click', () => {
    const uid = state.viewingProfileUid;
    closeUserProfile();
    if (uid) send({ cmd: 'block_user', userId: uid });
  });
  sectionsRoot.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter' && e.key !== ' ') return;
    const card = e.target.closest('.room-card, .fav-card, .history-card');
    if (!card) return;
    e.preventDefault();
    card.click();
  });
  sectionsRoot.addEventListener('mousemove', (e) => {
    const card = e.target.closest('.room-card');
    if (!card) { hideTooltip(); return; }
    if (ttActiveId === card.dataset.id) return;
    clearTimeout(ttTimer);
    const { clientX, clientY } = e;
    ttTimer = setTimeout(() => showTooltipFor(card, clientX, clientY), 260);
  });
  sectionsRoot.addEventListener('mouseleave', hideTooltip);

  // Draggable room splitter
  const splitter = $('room-splitter');
  const meshLayout = $('stage-room');
  splitter.addEventListener('mousedown', (e) => {
    if (e.button !== 0 || !state.chatVisible) return;
    e.preventDefault();
    meshLayout.classList.add('resizing');
    const onMove = (ev) => {
      const w = Math.max(260, Math.min(540, window.innerWidth - ev.clientX - 8));
      meshLayout.style.setProperty('--chat-width', `${w}px`);
    };
    const onUp = () => {
      meshLayout.classList.remove('resizing');
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
    };
    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);
  });

  // Unseen scroll-to-bottom button
  $('room-chat-scroll').addEventListener('scroll', () => {
    const sc = $('room-chat-scroll');
    if (sc.scrollHeight - sc.scrollTop - sc.clientHeight < 48) {
      state.unseenCount = 0;
      $('btn-chat-unseen').classList.add('hidden');
    }
  }, { passive: true });
  $('btn-chat-unseen').addEventListener('click', () => {
    const sc = $('room-chat-scroll');
    sc.scrollTo({ top: sc.scrollHeight, behavior: 'smooth' });
    state.unseenCount = 0;
    $('btn-chat-unseen').classList.add('hidden');
  });

  // Window drag & controls
  document.querySelectorAll('.win-btn').forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      send({ cmd: `win_${btn.dataset.win}` });
    });
  });
  document.querySelectorAll('.drag-area').forEach((area) => {
    area.addEventListener('mousedown', (e) => {
      if (e.button !== 0) return;
      if (e.target.closest('.no-drag, .win-controls, button, input, form')) return;
      send({ cmd: 'win_drag' });
    });
    area.addEventListener('dblclick', (e) => {
      if (e.target.closest('.no-drag, .win-controls, button, input, form')) return;
      send({ cmd: 'win_max' });
    });
  });

  document.addEventListener('keydown', (e) => {
    const inInput = ['INPUT', 'TEXTAREA'].includes(document.activeElement?.tagName || '');
    if (e.key === 'Escape') {
      if (!$('user-profile-modal').classList.contains('hidden')) {
        closeUserProfile();
        return;
      }
      if (!$('media-lightbox').classList.contains('hidden')) {
        closeLightbox();
        return;
      }
      if (state.replyTarget) {
        setReplyTarget(null);
        return;
      }
      if (document.body.classList.contains('room-fullscreen')) {
        document.body.classList.remove('room-fullscreen');
        return;
      }
      $('emoji-popover').classList.add('hidden');
      $('popover-profile').classList.add('hidden');
      $('btn-profile').setAttribute('aria-expanded', 'false');
      $('room-invite-panel').classList.add('hidden');
      $('btn-room-invite').setAttribute('aria-expanded', 'false');
      $('create-room-popover').classList.add('hidden');
      $('btn-create-room').setAttribute('aria-expanded', 'false');
      $('room-settings-panel').classList.add('hidden');
      $('btn-room-settings').setAttribute('aria-expanded', 'false');
      $('room-queue-panel').classList.add('hidden');
      $('btn-room-queue').setAttribute('aria-expanded', 'false');
      state.inviteOpen = false;
    } else if (e.key === 'F11' && state.room?.active) {
      e.preventDefault();
      document.body.classList.toggle('room-fullscreen');
    } else if ((e.ctrlKey || e.metaKey) && ['f', 'k'].includes(e.key.toLowerCase()) && state.auth?.signedIn && !state.room?.active) {
      e.preventDefault();
      if (state.homeTab !== 'rooms' && state.homeTab !== 'friends') setHomeTab('rooms');
      const target = state.homeTab === 'friends' ? $('friends-search-input') : $('nav-search-input');
      target.focus();
      target.select();
    } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'r' && state.auth?.signedIn && !state.room?.active) {
      e.preventDefault();
      requestAllMeshes(false);
    } else if (e.key === ' ' && !inInput && state.room?.active && state.room.role === 'host') {
      e.preventDefault();
      send({ cmd: 'set_playback', posMs: state.room.posMs || 0, play: !state.room.play });
    }
  });

  // Settings toggles (appearance + 18+ maturity + hide location)
  const dimChk = $('chk-dim-backdrop');
  const ambChk = $('chk-lobby-ambient');
  const cmpChk = $('chk-compact-cards');
  const matureChk = $('chk-allow-mature');
  const locChk = $('chk-hide-location');
  try {
    const savedDim = localStorage.getItem('rave_dim_backdrop') === '1';
    dimChk.checked = savedDim;
    document.body.classList.toggle('dim-backdrop', savedDim);
    const savedAmb = localStorage.getItem('rave_lobby_ambient');
    state.lobbyAmbientEnabled = savedAmb !== '0';
    ambChk.checked = state.lobbyAmbientEnabled;
    const savedCmp = localStorage.getItem('rave_compact_cards') === '1';
    cmpChk.checked = savedCmp;
    document.body.classList.toggle('compact-cards', savedCmp);
    const savedMat = localStorage.getItem('rave_hide_mature');
    state.hideMature = savedMat !== '0';
    matureChk.checked = !state.hideMature;
    locChk.checked = localStorage.getItem('rave_hide_location') === '1';
  } catch {}
  dimChk.addEventListener('change', () => {
    document.body.classList.toggle('dim-backdrop', dimChk.checked);
    try { localStorage.setItem('rave_dim_backdrop', dimChk.checked ? '1' : '0'); } catch {}
  });
  ambChk.addEventListener('change', () => {
    state.lobbyAmbientEnabled = ambChk.checked;
    try { localStorage.setItem('rave_lobby_ambient', ambChk.checked ? '1' : '0'); } catch {}
    if (!state.room?.active) {
      const firstThumb = state.lobbyAmbientEnabled
        ? ((state.sections.friends[0] || state.sections.public[0] || {}).video_thumbnail || '')
        : '';
      setAmbient(firstThumb, true);
    }
  });
  cmpChk.addEventListener('change', () => {
    document.body.classList.toggle('compact-cards', cmpChk.checked);
    try { localStorage.setItem('rave_compact_cards', cmpChk.checked ? '1' : '0'); } catch {}
  });
  matureChk.addEventListener('change', () => {
    const wantHide = !matureChk.checked;
    send({ cmd: 'set_hide_mature', hideMature: wantHide });
  });
  locChk.addEventListener('change', () => {
    const hide = locChk.checked;
    try { localStorage.setItem('rave_hide_location', hide ? '1' : '0'); } catch {}
    send({ cmd: 'set_hide_location', hideLocation: hide });
  });

  // Smooth client-side lobby progress tick (1s, viewport-only) + active room clock tick + 45s auto-refresh
  setInterval(() => {
    if (document.hidden) return;
    if (state.room?.active && state.room.play && state.lastRoomClockAt > 0) {
      const dt = Date.now() - state.lastRoomClockAt;
      state.lastRoomClockAt = Date.now();
      state.room.posMs = Math.min(state.room.durMs || Infinity, (state.room.posMs || 0) + dt);
      updateRoomClock(state.room.posMs, state.room.durMs, true, state.room.rtt || 0);
      return;
    }
    if (!state.auth?.signedIn || state.room?.active || state.ecoMode || state.homeTab !== 'rooms' || state.activeChip === 'history' || state.activeChip === 'fav' || state.loadedAt === 0) return;
    const elapsed = (Date.now() - state.loadedAt) / 1000;
    const vh = window.innerHeight || 800;
    const cards = sectionsRoot.getElementsByClassName('room-card');
    for (let i = 0; i < cards.length; i += 1) {
      const card = cards[i];
      const rect = card.getBoundingClientRect();
      if (rect.bottom < 0 || rect.top > vh) continue;
      const m = state.meshMap.get(card.dataset.id);
      if (!m || String(m.status || '').toLowerCase() !== 'play' || !m.video_duration_s) continue;
      const ratio = Math.max(0, Math.min(1, ((m.position_s || 0) + elapsed) / m.video_duration_s));
      const fill = card.querySelector('.card-progress-fill');
      if (fill) fill.style.setProperty('--progress', ratio.toFixed(3));
    }
  }, 1_000);
  setInterval(() => {
    if (!state.auth?.signedIn) return;
    if (!document.hidden && !state.room?.active && state.homeTab === 'friends' && state.friendsSubTab === 'dm' && state.activeDmThreadId) {
      send({ cmd: 'load_dm_messages', threadId: state.activeDmThreadId });
    }
  }, 6_000);
  // Background DM thread polling (every 25s even in lobby/minimized) so unread badge & tray notifications fire.
  setInterval(() => {
    if (!state.auth?.signedIn) return;
    send({ cmd: 'list_dm_threads' });
  }, 25_000);
  setInterval(() => {
    if (state.auth?.signedIn && !state.room?.active && !document.hidden && !state.loadingMeshes && !state.loadingMore && !state.serverSearchActive && state.activeChip !== 'history' && state.activeChip !== 'fav' && state.sections.public.length <= 24) {
      requestAllMeshes(true);
    }
  }, 45_000);

  // Login handlers
  $('btn-login-google').addEventListener('click', () => { markLastProvider('google'); send({ cmd: 'auth_google' }); });
  $('btn-login-facebook').addEventListener('click', () => { markLastProvider('facebook'); send({ cmd: 'auth_facebook' }); });
  $('btn-login-email-toggle').addEventListener('click', () => {
    $('login-providers').classList.add('hidden');
    $('login-email-form').classList.remove('hidden');
    $('btn-email-back').classList.remove('hidden');
    $('login-email-input').focus();
  });
  $('btn-email-back').addEventListener('click', () => {
    $('login-providers').classList.remove('hidden');
    $('login-email-form').classList.add('hidden');
    $('btn-email-back').classList.add('hidden');
  });
  $('login-email-form').addEventListener('submit', (e) => {
    e.preventDefault();
    const email = $('login-email-input').value.trim();
    if (email) { markLastProvider('email'); send({ cmd: 'auth_email', email }); }
  });
  $('btn-login-cancel').addEventListener('click', () => send({ cmd: 'auth_cancel' }));
  $('btn-login-challenge').addEventListener('click', () => {
    if (state.auth?.challengeUrl) send({ cmd: 'auth_open_challenge', url: state.auth.challengeUrl });
  });
  $('btn-login-verify').addEventListener('click', () => send({ cmd: 'auth_check' }));

  // Home NavBar actions
  $('btn-nav-rooms').addEventListener('click', () => {
    setHomeTab('rooms');
    $('stage-lobby').scrollTo({ top: 0, behavior: 'smooth' });
  });
  $('btn-nav-logo').addEventListener('click', () => {
    setHomeTab('rooms');
    $('stage-lobby').scrollTo({ top: 0, behavior: 'smooth' });
  });
  $('btn-nav-friends').addEventListener('click', () => {
    setHomeTab('friends');
  });
  $('btn-friends-refresh').addEventListener('click', requestFriends);
  let userSearchTimer = null;
  $('friends-search-input').addEventListener('input', (e) => {
    state.friendsFilter = e.target.value;
    renderFriends();
    clearTimeout(userSearchTimer);
    const trimmed = e.target.value.trim();
    if (trimmed.length >= 2) {
      userSearchTimer = setTimeout(() => {
        state.userSearchReqId += 1;
        send({ cmd: 'search_users', query: trimmed, reqId: state.userSearchReqId });
      }, 300);
    } else {
      state.userSearchReqId += 1;
      state.userSearchResults = [];
      renderFriends();
    }
  });
  $('friends-search-list').addEventListener('click', (e) => {
    const btn = e.target.closest('[data-add-uid]');
    if (!btn || btn.disabled) return;
    const uid = Number(btn.dataset.addUid);
    if (!uid) return;
    btn.disabled = true;
    btn.textContent = 'Отправлено';
    send({ cmd: 'request_friend', userId: uid });
  });
  // Profile inline edit + avatar upload inside dedicated Settings view
  $('btn-change-avatar').addEventListener('click', () => $('avatar-file-input').click());
  $('avatar-file-input').addEventListener('change', (e) => {
    const file = e.target.files && e.target.files[0];
    e.target.value = '';
    if (!file) return;
    if (file.size > 5 * 1024 * 1024) {
      showToast('Файл больше 5 МБ', 'err');
      return;
    }
    const reader = new FileReader();
    reader.onload = () => {
      const res = String(reader.result || '');
      const idx = res.indexOf(',');
      if (idx < 0) return;
      showToast('Загрузка аватара…', 'info');
      send({
        cmd: 'upload_avatar',
        mime: file.type || 'image/jpeg',
        data: res.slice(idx + 1),
        aspectRatio: '1',
      });
    };
    reader.readAsDataURL(file);
  });
  $('set-profile-form').addEventListener('submit', (e) => {
    e.preventDefault();
    const name = $('set-edit-name').value.trim();
    const handle = $('set-edit-handle').value.trim();
    if (!name && !handle) return;
    send({ cmd: 'update_profile', name, handle });
  });

  // Sound notifications + Blocklist (#3)
  const sndChk = $('chk-sound-notify');
  // Settings left-rail section switching + keyboard nav (exact Rave SettingsRoot)
  const railBtns = Array.from(document.querySelectorAll('.set-rail-btn'));
  const selectSettingsTab = (btn) => {
    const target = btn.dataset.stabBtn;
    railBtns.forEach((b) => {
      const on = b === btn;
      b.classList.toggle('active', on);
      b.setAttribute('aria-selected', on ? 'true' : 'false');
    });
    document.querySelectorAll('[data-stab]').forEach((sec) => {
      sec.classList.toggle('hidden', sec.dataset.stab !== target);
    });
    const scrollBox = $('settings-content-scroll');
    if (scrollBox) scrollBox.scrollTo({ top: 0 });
  };
  railBtns.forEach((btn, idx) => {
    btn.addEventListener('click', () => selectSettingsTab(btn));
    btn.addEventListener('keydown', (e) => {
      let next = -1;
      if (e.key === 'ArrowDown' || e.key === 'ArrowRight') next = (idx + 1) % railBtns.length;
      else if (e.key === 'ArrowUp' || e.key === 'ArrowLeft') next = (idx - 1 + railBtns.length) % railBtns.length;
      else if (e.key === 'Home') next = 0;
      else if (e.key === 'End') next = railBtns.length - 1;
      if (next >= 0) {
        e.preventDefault();
        selectSettingsTab(railBtns[next]);
        railBtns[next].focus();
      }
    });
  });
  // Windows Autostart toggle (#5)
  const autoChk = $('chk-autostart');
  try {
    if (autoChk) autoChk.checked = localStorage.getItem('rave_autostart') === '1';
  } catch {}
  if (autoChk) {
    autoChk.addEventListener('change', () => {
      const on = autoChk.checked;
      try { localStorage.setItem('rave_autostart', on ? '1' : '0'); } catch {}
      send({ cmd: 'set_autostart', enabled: on });
    });
  }
  // Always-on-Top window pin button (#4)
  const pinBtn = $('btn-room-pin');
  if (pinBtn) {
    pinBtn.addEventListener('click', () => {
      state.windowPinned = !state.windowPinned;
      pinBtn.classList.toggle('selected', state.windowPinned);
      pinBtn.setAttribute('aria-pressed', state.windowPinned ? 'true' : 'false');
      send({ cmd: 'set_topmost', enabled: state.windowPinned });
      showToast(state.windowPinned ? 'Окно закреплено поверх всех' : 'Закрепление снято', 'info');
    });
  }
  const ecoChk = $('chk-eco-mode');
  try {
    state.ecoMode = localStorage.getItem('rave_eco_mode') === '1';
    if (ecoChk) ecoChk.checked = state.ecoMode;
    document.body.classList.toggle('eco-mode', state.ecoMode);
  } catch {}
  if (ecoChk) {
    ecoChk.addEventListener('change', () => {
      state.ecoMode = ecoChk.checked;
      document.body.classList.toggle('eco-mode', state.ecoMode);
      try { localStorage.setItem('rave_eco_mode', state.ecoMode ? '1' : '0'); } catch {}
    });
  }
  const vVol = $('rng-voice-vol');
  const vLbl = $('voice-vol-label');
  const vWrap = $('voice-vol-wrap');
  try {
    const savedVol = Number(localStorage.getItem('rave_voice_vol') ?? '100');
    const clamped = Number.isFinite(savedVol) ? Math.max(0, Math.min(100, savedVol)) : 100;
    state.voiceVolume = clamped / 100;
    if (vVol) vVol.value = String(clamped);
    if (vLbl) vLbl.textContent = `${clamped}%`;
    if (vWrap) vWrap.style.setProperty('--ratio', String(clamped / 100));
  } catch {}
  if (vVol) {
    vVol.addEventListener('input', () => {
      const pct = Math.max(0, Math.min(100, Number(vVol.value) || 0));
      state.voiceVolume = pct / 100;
      if (vLbl) vLbl.textContent = `${pct}%`;
      if (vWrap) vWrap.style.setProperty('--ratio', String(pct / 100));
      state.rtcConsumers.forEach((el) => { el.volume = state.voiceVolume; });
      try { localStorage.setItem('rave_voice_vol', String(pct)); } catch {}
    });
  }
  const trayChk = $('chk-minimize-tray');
  try {
    const savedTray = localStorage.getItem('rave_minimize_tray') === '1';
    if (trayChk) {
      trayChk.checked = savedTray;
      send({ cmd: 'set_minimize_tray', enabled: savedTray });
    }
  } catch {}
  if (trayChk) {
    trayChk.addEventListener('change', () => {
      const on = trayChk.checked;
      try { localStorage.setItem('rave_minimize_tray', on ? '1' : '0'); } catch {}
      send({ cmd: 'set_minimize_tray', enabled: on });
    });
  }
  const updBtn = $('btn-check-updates');
  if (updBtn) {
    updBtn.addEventListener('click', () => {
      updBtn.disabled = true;
      updBtn.textContent = 'Проверяем…';
      send({ cmd: 'check_updates' });
    });
  }
  const relBtn = $('btn-open-releases');
  if (relBtn) {
    relBtn.addEventListener('click', () => {
      if (relBtn.dataset.downloadUrl) {
        relBtn.disabled = true;
        relBtn.textContent = 'Загрузка…';
        send({ cmd: 'download_update', url: relBtn.dataset.downloadUrl });
      } else {
        send({ cmd: 'open_external', url: relBtn.dataset.url || 'https://github.com/hatetilldeath/Rave-Rust/releases' });
      }
    });
  }
  try {
    const savedSnd = localStorage.getItem('rave_sound_notify');
    state.soundNotify = savedSnd !== '0';
    sndChk.checked = state.soundNotify;
  } catch {}
  sndChk.addEventListener('change', () => {
    state.soundNotify = sndChk.checked;
    try { localStorage.setItem('rave_sound_notify', sndChk.checked ? '1' : '0'); } catch {}
    if (state.soundNotify) playChime();
  });
  $('btn-blocked-refresh').addEventListener('click', () => send({ cmd: 'list_blocked' }));
  $('blocked-list').addEventListener('click', (e) => {
    const btn = e.target.closest('[data-unblock-uid]');
    if (!btn) return;
    btn.disabled = true;
    send({ cmd: 'unblock_user', userId: Number(btn.dataset.unblockUid) });
  });

  function rtcRpc(method, data = {}) {
    return new Promise((resolve, reject) => {
      state.rtcReqSeq += 1;
      const reqId = state.rtcReqSeq;
      const timer = setTimeout(() => {
        state.rtcPending.delete(reqId);
        reject(new Error(`Timeout: ${method}`));
      }, 9000);
      state.rtcPending.set(reqId, { resolve, reject, timer });
      send({ cmd: 'rtc_request', reqId, method, data });
    });
  }
  function extractDtlsParamsFromSdp(sdp) {
    const fps = [];
    const lines = String(sdp || '').split(/\r?\n/);
    for (const line of lines) {
      const m = line.match(/^a=fingerprint:(\S+)\s+(\S+)/i);
      if (m) fps.push({ algorithm: m[1].toLowerCase(), value: m[2].toUpperCase() });
    }
    return { role: 'client', fingerprints: fps };
  }
  function extractOpusRtpFromSdp(sdp) {
    const lines = String(sdp || '').split(/\r?\n/);
    let pt = 111;
    let ssrc = 0;
    for (const line of lines) {
      const pm = line.match(/^a=rtpmap:(\d+)\s+opus\/48000\/2/i);
      if (pm) pt = Number(pm[1]);
      const sm = line.match(/^a=ssrc:(\d+)\s+cname:/i);
      if (sm && !ssrc) ssrc = Number(sm[1]);
    }
    return {
      mid: '0',
      codecs: [{
        mimeType: 'audio/opus',
        payloadType: pt,
        clockRate: 48000,
        channels: 2,
        parameters: { minptime: 10, useinbandfec: 1 },
        rtcpFeedback: [{ type: 'transport-cc' }],
      }],
      encodings: ssrc ? [{ ssrc }] : [],
    };
  }
  function buildMediasoupAnswerSdp(tr, offerSdp, direction = 'recvonly', consumerParams = null) {
    const ice = tr.iceParameters || {};
    const dtls = tr.dtlsParameters || {};
    const fp = (dtls.fingerprints || []).find((f) => f.algorithm === 'sha-256') || (dtls.fingerprints || [])[0];
    const consumerCodec = consumerParams && Array.isArray(consumerParams.codecs) ? consumerParams.codecs[0] : null;
    const pt = (consumerCodec && consumerCodec.payloadType) || extractOpusRtpFromSdp(offerSdp).codecs[0].payloadType;
    const consumerSsrc = consumerParams && Array.isArray(consumerParams.encodings) && consumerParams.encodings[0]
      ? consumerParams.encodings[0].ssrc
      : null;
    const cands = (tr.iceCandidates || []).map((c) => {
      const ip = c.ip || c.address || '127.0.0.1';
      const proto = String(c.protocol || 'udp').toLowerCase();
      return `a=candidate:${c.foundation || '1'} 1 ${proto} ${c.priority || 2122260223} ${ip} ${c.port || 0} typ ${c.type || 'host'}`;
    });
    const out = [
      'v=0',
      'o=mediasoup 0 0 IN IP4 0.0.0.0',
      's=-',
      't=0 0',
      'a=group:BUNDLE 0',
      'a=msid-semantic: WMS *',
      `m=audio 7 UDP/TLS/RTP/SAVPF ${pt}`,
      'c=IN IP4 127.0.0.1',
      'a=mid:0',
      `a=${direction}`,
      'a=rtcp-mux',
      'a=ice-lite',
      `a=ice-ufrag:${ice.usernameFragment || ''}`,
      `a=ice-pwd:${ice.password || ''}`,
      fp ? `a=fingerprint:${fp.algorithm} ${fp.value}` : '',
      'a=setup:passive',
      `a=rtpmap:${pt} opus/48000/2`,
      `a=fmtp:${pt} minptime=10;useinbandfec=1`,
      consumerSsrc ? `a=ssrc:${consumerSsrc} cname:rave-sfu` : '',
      ...cands,
      '',
    ].filter((x, idx, arr) => x !== '' || idx === arr.length - 1);
    return out.join('\r\n');
  }
  function stopLocalMic() {
    if (state.rtcProducerId && state.room?.active) {
      const pid = state.rtcProducerId;
      state.rtcProducerId = null;
      rtcRpc('closeProducer', { producerId: pid }).catch(() => {});
    }
    if (state.rtcPc) {
      try { state.rtcPc.close(); } catch {}
      state.rtcPc = null;
    }
    if (state.micRaf) {
      cancelAnimationFrame(state.micRaf);
      state.micRaf = 0;
    }
    if (state.micAudioCtx) {
      try { state.micAudioCtx.close(); } catch {}
      state.micAudioCtx = null;
    }
    if (state.micStream) {
      try { state.micStream.getTracks().forEach((t) => t.stop()); } catch {}
      state.micStream = null;
    }
    const btn = $('btn-room-mic');
    if (btn) {
      btn.classList.remove('mic-live');
      btn.style.setProperty('--mic-level', '0');
      btn.setAttribute('aria-pressed', 'false');
    }
  }
  function hasWebRtcOpus() {
    try {
      const caps = window.RTCRtpSender && RTCRtpSender.getCapabilities
        ? RTCRtpSender.getCapabilities('audio')
        : null;
      return !!(caps && Array.isArray(caps.codecs) && caps.codecs.some((c) => /opus/i.test(c.mimeType || '')));
    } catch {
      return false;
    }
  }
  function startMicMeter(stream, btn) {
    try {
      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      if (!AudioCtx) return;
      const ctx = new AudioCtx();
      const src = ctx.createMediaStreamSource(stream);
      const analyser = ctx.createAnalyser();
      analyser.fftSize = 256;
      src.connect(analyser);
      const buf = new Uint8Array(analyser.frequencyBinCount);
      state.micAudioCtx = ctx;
      let lastPaint = 0;
      const step = (ts) => {
        if (!state.micStream) return;
        if (ts - lastPaint >= 66) {
          lastPaint = ts;
          analyser.getByteTimeDomainData(buf);
          let sum = 0;
          for (let i = 0; i < buf.length; i += 1) {
            const d = (buf[i] - 128) / 128;
            sum += d * d;
          }
          const rms = Math.min(1, Math.sqrt(sum / buf.length) * 3.8);
          btn.style.setProperty('--mic-level', rms.toFixed(2));
        }
        state.micRaf = requestAnimationFrame(step);
      };
      state.micRaf = requestAnimationFrame(step);
    } catch {}
  }
  $('btn-room-mic').addEventListener('click', async () => {
    if (state.micStream) {
      stopLocalMic();
      showToast('Микрофон выключен', 'info');
      return;
    }
    try {
      if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
        showToast('WebRTC микрофон недоступен в этой среде', 'err');
        return;
      }
      const stream = await navigator.mediaDevices.getUserMedia({
        audio: { noiseSuppression: true, echoCancellation: true, autoGainControl: true },
      });
      if (!state.room?.active) {
        stream.getTracks().forEach((t) => t.stop());
        return;
      }
      state.micStream = stream;
      const btn = $('btn-room-mic');
      btn.classList.add('mic-live');
      btn.setAttribute('aria-pressed', 'true');
      startMicMeter(stream, btn);
      const opus = hasWebRtcOpus() ? 'Opus ✓' : 'без Opus';
      if (state.room?.rtcReady && window.RTCPeerConnection) {
        try {
          const tr = await rtcRpc('createWebRtcTransport', {
            forceTcp: false,
            producing: true,
            consuming: false,
            sctpCapabilities: { numStreams: { OS: 1024, MIS: 1024 } },
          });
          if (!tr || !tr.id) throw new Error('Пустой ответ transport');
          const pc = new RTCPeerConnection({ iceServers: [] });
          state.rtcPc = pc;
          const track = stream.getAudioTracks()[0];
          if (track) pc.addTrack(track, stream);
          const offer = await pc.createOffer({ offerToReceiveAudio: false });
          await pc.setLocalDescription(offer);
          const dtlsParams = extractDtlsParamsFromSdp(offer.sdp);
          await rtcRpc('connectWebRtcTransport', { transportId: tr.id, dtlsParameters: dtlsParams });
          const ansSdp = buildMediasoupAnswerSdp(tr, offer.sdp);
          await pc.setRemoteDescription({ type: 'answer', sdp: ansSdp });
          const prod = await rtcRpc('produce', {
            transportId: tr.id,
            kind: 'audio',
            rtpParameters: extractOpusRtpFromSdp(offer.sdp),
          });
          if (prod && prod.id) state.rtcProducerId = prod.id;
          showToast(`Голос подключён к Mercury SFU (${opus})`, 'ok');
          return;
        } catch (err) {
          console.warn('Mercury WebRTC bridge fallback:', err);
          if (state.rtcPc) { try { state.rtcPc.close(); } catch {} state.rtcPc = null; }
          showToast(`Микрофон локально активен (${opus} · SFU: ${err.message || 'ошибка'})`, 'info');
          return;
        }
      }
      const sfuHint = state.room?.rtcReady
        ? `SFU готов (${Number(state.room.rtcCodecCount || 0)} кодеков), ${opus}`
        : `локальный WebRTC, ${opus}`;
      showToast(`Микрофон активен (${sfuHint})`, 'ok');
    } catch {
      showToast('Доступ к микрофону отклонён', 'err');
    }
  });
  $('dm-send-input').addEventListener('keydown', (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
      e.preventDefault();
      $('dm-send-form').requestSubmit();
    }
  });

  // In-room Like / Skip / Queue / Switch Video (#2)
  $('btn-room-like').addEventListener('click', () => {
    if (!state.room?.active) return;
    send({ cmd: 'like_skip', like: true, url: state.room.videoUrl || '' });
  });
  $('btn-room-skip').addEventListener('click', () => {
    if (!state.room?.active) return;
    send({ cmd: 'like_skip', like: false, url: state.room.videoUrl || '' });
  });
  $('btn-room-queue').addEventListener('click', (e) => {
    e.stopPropagation();
    const panel = $('room-queue-panel');
    const hidden = panel.classList.toggle('hidden');
    $('btn-room-queue').setAttribute('aria-expanded', hidden ? 'false' : 'true');
    if (!hidden) $('room-queue-url').focus();
  });
  $('btn-queue-append').addEventListener('click', () => {
    const url = $('room-queue-url').value.trim();
    if (!url) return;
    send({ cmd: 'queue_room_video', url });
    $('room-queue-url').value = '';
    $('room-queue-panel').classList.add('hidden');
    $('btn-room-queue').setAttribute('aria-expanded', 'false');
  });
  $('room-queue-form').addEventListener('submit', (e) => {
    e.preventDefault();
    const url = $('room-queue-url').value.trim();
    if (!url) return;
    send({ cmd: 'switch_room_video', url });
    $('room-queue-url').value = '';
    $('room-queue-panel').classList.add('hidden');
    $('btn-room-queue').setAttribute('aria-expanded', 'false');
  });
  let queueYtTimer = null;
  $('room-queue-url').addEventListener('input', (e) => {
    clearTimeout(queueYtTimer);
    const val = e.target.value.trim();
    if (parseYouTubeId(val) || val.length < 2) {
      state.ytSearchItems = [];
      renderQueueYtSearch();
      return;
    }
    queueYtTimer = setTimeout(() => {
      state.ytSearchTarget = 'queue';
      state.ytSearchReqId += 1;
      send({ cmd: 'search_youtube', query: val, reqId: state.ytSearchReqId });
    }, 320);
  });
  $('queue-yt-results').addEventListener('click', (e) => {
    const addBtn = e.target.closest('[data-q-add]');
    if (addBtn) {
      send({ cmd: 'queue_room_video', url: addBtn.dataset.qAdd });
      $('queue-yt-results').classList.add('hidden');
      $('room-queue-url').value = '';
      showToast('Добавлено в очередь', 'ok');
      return;
    }
    const playBtn = e.target.closest('[data-q-play]');
    if (playBtn) {
      send({ cmd: 'switch_room_video', url: playBtn.dataset.qPlay });
      $('room-queue-panel').classList.add('hidden');
      $('btn-room-queue').setAttribute('aria-expanded', 'false');
      $('queue-yt-results').classList.add('hidden');
      $('room-queue-url').value = '';
    }
  });
  document.addEventListener('click', (e) => {
    if (!e.target.closest('#room-queue-panel, #btn-room-queue')) {
      $('room-queue-panel').classList.add('hidden');
      $('btn-room-queue').setAttribute('aria-expanded', 'false');
    }
  });

  // Room leader settings & member moderation (#1)
  $('btn-room-settings').addEventListener('click', (e) => {
    e.stopPropagation();
    const panel = $('room-settings-panel');
    const hidden = panel.classList.toggle('hidden');
    $('btn-room-settings').setAttribute('aria-expanded', hidden ? 'false' : 'true');
  });
  $('btn-rs-save').addEventListener('click', () => {
    send({
      cmd: 'update_room_settings',
      isPublic: $('rs-public').checked,
      isFriend: $('rs-friend').checked,
      isLocal: $('rs-local').checked,
      playMode: $('rs-playmode').value,
      voipMode: $('rs-voipmode').value,
    });
    $('room-settings-panel').classList.add('hidden');
    $('btn-room-settings').setAttribute('aria-expanded', 'false');
  });
  document.addEventListener('click', (e) => {
    if (!e.target.closest('#room-settings-panel, #btn-room-settings')) {
      $('room-settings-panel').classList.add('hidden');
      $('btn-room-settings').setAttribute('aria-expanded', 'false');
    }
  });
  $('room-members-panel').addEventListener('click', (e) => {
    const pr = e.target.closest('[data-promote-uid]');
    if (pr) { send({ cmd: 'transfer_leadership', userId: Number(pr.dataset.promoteUid) }); return; }
    const kk = e.target.closest('[data-kick-uid]');
    if (kk) { send({ cmd: 'kick_user', userId: Number(kk.dataset.kickUid) }); return; }
    const bk = e.target.closest('[data-block-uid]');
    if (bk) {
      e.stopPropagation();
      if (bk.dataset.confirm !== '1') {
        bk.dataset.confirm = '1';
        bk.title = 'Нажмите ещё раз для блокировки';
        bk.classList.add('confirming');
        setTimeout(() => {
          if (bk.isConnected && bk.dataset.confirm === '1') {
            bk.dataset.confirm = '0';
            bk.title = 'Заблокировать';
            bk.classList.remove('confirming');
          }
        }, 3500);
        return;
      }
      send({ cmd: 'block_user', userId: Number(bk.dataset.blockUid) });
    }
  });

  // YouTube search inside + create-room popover (#2)
  let ytSearchTimer = null;
  $('create-room-url').addEventListener('input', (e) => {
    clearTimeout(ytSearchTimer);
    const val = e.target.value.trim();
    if (parseYouTubeId(val) || val.length < 2) {
      state.ytSearchReqId += 1;
      state.ytSearchItems = [];
      renderYtSearch();
      return;
    }
    ytSearchTimer = setTimeout(() => {
      state.ytSearchTarget = 'create';
      state.ytSearchReqId += 1;
      send({ cmd: 'search_youtube', query: val, reqId: state.ytSearchReqId });
    }, 320);
  });
  $('yt-search-results').addEventListener('click', (e) => {
    const row = e.target.closest('[data-yt-url]');
    if (!row || state.creatingRoom) return;
    const url = row.dataset.ytUrl;
    state.creatingRoom = true;
    $('create-room-url').value = url;
    $('btn-create-room-submit').disabled = true;
    $('btn-create-room-submit').textContent = 'Создание…';
    send({ cmd: 'create_youtube_room', url });
  });

  // Create official YouTube room popover
  $('btn-create-room').addEventListener('click', (e) => {
    e.stopPropagation();
    const pop = $('create-room-popover');
    const hidden = pop.classList.toggle('hidden');
    $('btn-create-room').setAttribute('aria-expanded', hidden ? 'false' : 'true');
    if (!hidden) $('create-room-url').focus();
  });
  $('btn-create-room-cancel').addEventListener('click', () => {
    $('create-room-popover').classList.add('hidden');
    $('btn-create-room').setAttribute('aria-expanded', 'false');
  });
  $('create-room-form').addEventListener('submit', (e) => {
    e.preventDefault();
    if (state.creatingRoom) return;
    const url = $('create-room-url').value.trim();
    if (!url) return;
    state.creatingRoom = true;
    $('btn-create-room-submit').disabled = true;
    $('btn-create-room-submit').textContent = 'Создание…';
    send({ cmd: 'create_youtube_room', url });
  });
  document.addEventListener('click', (e) => {
    if (!e.target.closest('#create-room-popover, #btn-create-room')) {
      $('create-room-popover').classList.add('hidden');
      $('btn-create-room').setAttribute('aria-expanded', 'false');
    }
  });
  $('friends-requests-list').addEventListener('click', (e) => {
    const btn = e.target.closest('[data-friend-act]');
    if (!btn) return;
    const uid = Number(btn.dataset.uid);
    const action = btn.dataset.friendAct;
    if (!uid || !action) return;
    btn.disabled = true;
    send({ cmd: 'friend_action', userId: uid, action });
  });
  function setFriendsSubTab(sub) {
    state.friendsSubTab = sub;
    const isDm = sub === 'dm';
    $('friends-pane-list').classList.toggle('hidden', isDm);
    $('friends-pane-dm').classList.toggle('hidden', !isDm);
    $('btn-ftab-friends').classList.toggle('active', !isDm);
    $('btn-ftab-friends').setAttribute('aria-selected', isDm ? 'false' : 'true');
    $('btn-ftab-dm').classList.toggle('active', isDm);
    $('btn-ftab-dm').setAttribute('aria-selected', isDm ? 'true' : 'false');
    if (isDm) {
      state.dmUnreadCount = 0;
      updateDmUnreadBadge();
      send({ cmd: 'list_dm_threads' });
    }
  }

  function updateDmUnreadBadge() {
    const b = $('dm-unread-badge');
    if (!b) return;
    const n = Math.min(99, state.dmUnreadCount || 0);
    b.textContent = n > 0 ? String(n) : '0';
    b.classList.toggle('hidden', n === 0);
  }

  function loadDmDraft(tid) {
    try { return localStorage.getItem(`rave_dm_draft_${tid}`) || ''; } catch { return ''; }
  }
  function saveDmDraft(tid, text) {
    if (!tid) return;
    try {
      if (text) localStorage.setItem(`rave_dm_draft_${tid}`, text);
      else localStorage.removeItem(`rave_dm_draft_${tid}`);
    } catch {}
  }

  function renderQueueYtSearch() {
    const box = $('queue-yt-results');
    if (!box) return;
    const items = state.ytSearchItems || [];
    box.classList.toggle('hidden', items.length === 0);
    box.innerHTML = items.map((it) => `
      <div class="yt-res-row queue-yt-row">
        <img class="yt-res-thumb" src="${esc(safeHttpUrl(it.thumbnail) || '')}" alt="" loading="lazy" />
        <div class="yt-res-meta">
          <div class="yt-res-title">${esc(it.title)}</div>
          <div class="yt-res-sub">${esc([it.author, it.duration].filter(Boolean).join(' · '))}</div>
        </div>
        <div class="queue-yt-acts">
          <button type="button" class="pill-btn queue-mini-btn" data-q-add="${esc(it.url)}" title="В очередь">+</button>
          <button type="button" class="pill-btn pill-primary queue-mini-btn" data-q-play="${esc(it.url)}" title="Включить">${PLAY_SVG_SM}</button>
        </div>
      </div>
    `).join('');
  }

  function renderDmThreads() {
    const el = $('dm-threads-list');
    const items = state.dmThreads || [];
    $('dm-threads-empty').classList.toggle('hidden', items.length > 0);
    el.innerHTML = items.map((t) => {
      const active = t.thread_id === state.activeDmThreadId;
      return `<button type="button" class="dm-thread-row${active ? ' active' : ''}" data-tid="${esc(t.thread_id)}">
        ${avatarHtml(t.peer_name, t.peer_avatar, 'avatar-sm', false)}
        <div class="friend-meta">
          <div class="friend-name">${esc(t.peer_name)}</div>
          <div class="friend-sub">${esc(t.last_text || 'Открыть диалог')}</div>
        </div>
      </button>`;
    }).join('');
  }

  function renderDmChat() {
    const thr = state.dmThreads.find((t) => t.thread_id === state.activeDmThreadId);
    $('dm-chat-head').textContent = thr ? thr.peer_name : 'Выберите диалог или напишите другу';
    const invBtn = $('btn-dm-invite');
    if (invBtn) invBtn.classList.toggle('hidden', !(thr && state.room?.active && thr.peer_id));
    $('dm-send-form').classList.toggle('hidden', !thr);
    if (thr) {
      const inp = $('dm-send-input');
      if (document.activeElement !== inp) inp.value = loadDmDraft(thr.thread_id);
    }
    const list = $('dm-messages-list');
    const msgs = state.dmMessages || [];
    $('dm-messages-empty').classList.toggle('hidden', !thr || msgs.length > 0);
    const myId = state.auth?.session?.userId;
    list.innerHTML = msgs.map((m, idx) => {
      const own = Number(m.from) === Number(myId);
      const prev = idx > 0 ? msgs[idx - 1] : null;
      const grouped = prev && Number(prev.from) === Number(m.from)
        && ((m.ts_ms && prev.ts_ms) ? (m.ts_ms - prev.ts_ms) < 180000 : false);
      const safeMedia = safeHttpUrl(m.media_url);
      const imgHtml = safeMedia ? `<img class="chat-media-img" src="${esc(safeMedia)}" alt="" loading="lazy" />` : '';
      const tsStr = fmtClockFromMs(m.ts_ms);
      return `<div class="dm-msg${own ? ' own' : ''}${grouped ? ' grouped' : ''}">${linkifyEscaped(m.text)}${imgHtml}${tsStr ? `<div class="dm-msg-time">${tsStr}</div>` : ''}</div>`;
    }).join('');
    const sc = $('dm-messages-scroll');
    sc.scrollTop = sc.scrollHeight;
  }

  function renderYtSearch() {
    const box = $('yt-search-results');
    const items = state.ytSearchItems || [];
    box.classList.toggle('hidden', items.length === 0);
    box.innerHTML = items.map((it) => `
      <button type="button" class="yt-res-row" data-yt-url="${esc(it.url)}">
        <img class="yt-res-thumb" src="${esc(safeHttpUrl(it.thumbnail) || '')}" alt="" loading="lazy" />
        <div class="yt-res-meta">
          <div class="yt-res-title">${esc(it.title)}</div>
          <div class="yt-res-sub">${esc([it.author, it.duration].filter(Boolean).join(' · '))}</div>
        </div>
      </button>
    `).join('');
  }

  $('btn-ftab-friends').addEventListener('click', () => setFriendsSubTab('friends'));
  $('btn-ftab-dm').addEventListener('click', () => setFriendsSubTab('dm'));
  $('btn-dm-refresh').addEventListener('click', () => send({ cmd: 'list_dm_threads' }));
  $('dm-threads-list').addEventListener('click', (e) => {
    const row = e.target.closest('[data-tid]');
    if (!row) return;
    if (state.activeDmThreadId) saveDmDraft(state.activeDmThreadId, $('dm-send-input').value);
    state.activeDmThreadId = row.dataset.tid;
    state.dmMessages = [];
    state.lastDmSig = '';
    $('dm-send-input').value = loadDmDraft(state.activeDmThreadId);
    renderDmThreads();
    renderDmChat();
    send({ cmd: 'load_dm_messages', threadId: state.activeDmThreadId });
  });
  $('dm-send-input').addEventListener('input', (e) => {
    if (state.activeDmThreadId) saveDmDraft(state.activeDmThreadId, e.target.value);
  });
  $('btn-dm-invite').addEventListener('click', () => {
    const thr = state.dmThreads.find((t) => t.thread_id === state.activeDmThreadId);
    if (thr && thr.peer_id) send({ cmd: 'invite_friend', userId: Number(thr.peer_id) });
  });
  $('dm-send-form').addEventListener('submit', (e) => {
    e.preventDefault();
    const text = $('dm-send-input').value.trim();
    if (!text || !state.activeDmThreadId) return;
    send({ cmd: 'send_dm', threadId: state.activeDmThreadId, text });
  });

  $('friends-list').addEventListener('click', (e) => {
    const dmBtn = e.target.closest('[data-dm-uid]');
    if (dmBtn) {
      e.stopPropagation();
      send({ cmd: 'open_dm', userId: Number(dmBtn.dataset.dmUid) });
      return;
    }
    const unfBtn = e.target.closest('[data-unfriend-uid]');
    if (unfBtn) {
      e.stopPropagation();
      if (!unfBtn.classList.contains('armed')) {
        unfBtn.classList.add('armed');
        unfBtn.textContent = 'Удалить?';
        setTimeout(() => { unfBtn.classList.remove('armed'); unfBtn.innerHTML = ICO_CLOSE; }, 3500);
        return;
      }
      send({ cmd: 'unfriend', userId: Number(unfBtn.dataset.unfriendUid) });
      return;
    }
    const card = e.target.closest('.friend-card.joinable');
    if (!card) return;
    const mesh = state.meshMap.get(card.dataset.meshId);
    if (mesh) send({ cmd: 'join_mesh', id: mesh.id, meta: mesh });
  });
  $('friends-list').addEventListener('keydown', (e) => {
    if (e.key !== 'Enter' && e.key !== ' ') return;
    const card = e.target.closest('.friend-card.joinable');
    if (!card) return;
    e.preventDefault();
    const mesh = state.meshMap.get(card.dataset.meshId);
    if (mesh) send({ cmd: 'join_mesh', id: mesh.id, meta: mesh });
  });
  $('btn-room-invite').addEventListener('click', (e) => {
    e.stopPropagation();
    const panel = $('room-invite-panel');
    state.inviteOpen = panel.classList.toggle('hidden') === false;
    $('btn-room-invite').setAttribute('aria-expanded', state.inviteOpen ? 'true' : 'false');
    if (state.inviteOpen) {
      if (state.friends.length === 0 && !state.friendsLoading) requestFriends();
      renderInvitePanel();
    }
  });
  $('btn-invite-refresh').addEventListener('click', () => {
    requestFriends();
    renderInvitePanel();
  });
  $('room-invite-list').addEventListener('click', (e) => {
    const btn = e.target.closest('[data-invite-uid]');
    if (!btn || btn.disabled) return;
    const uid = Number(btn.dataset.inviteUid);
    if (!uid) return;
    btn.disabled = true;
    btn.textContent = 'Отправлено';
    send({ cmd: 'invite_friend', userId: uid });
  });
  document.addEventListener('click', (e) => {
    if (!e.target.closest('#room-invite-panel, #btn-room-invite')) {
      $('room-invite-panel').classList.add('hidden');
      $('btn-room-invite').setAttribute('aria-expanded', 'false');
      state.inviteOpen = false;
    }
  });
  const toggleProfile = (e) => {
    e.stopPropagation();
    const hidden = $('popover-profile').classList.toggle('hidden');
    $('btn-profile').setAttribute('aria-expanded', hidden ? 'false' : 'true');
  };
  $('btn-profile').addEventListener('click', toggleProfile);
  $('btn-nav-settings').addEventListener('click', () => {
    $('popover-profile').classList.add('hidden');
    $('btn-profile').setAttribute('aria-expanded', 'false');
    setHomeTab('settings');
  });
  $('btn-pop-settings').addEventListener('click', () => {
    $('popover-profile').classList.add('hidden');
    $('btn-profile').setAttribute('aria-expanded', 'false');
    setHomeTab('settings');
  });
  document.addEventListener('click', (e) => {
    if (!e.target.closest('#popover-profile, #btn-profile')) {
      $('popover-profile').classList.add('hidden');
      $('btn-profile').setAttribute('aria-expanded', 'false');
    }
  });
  $('btn-pop-logout').addEventListener('click', () => {
    $('popover-profile').classList.add('hidden');
    send({ cmd: 'auth_logout' });
  });
  $('btn-set-logout').addEventListener('click', () => {
    send({ cmd: 'auth_logout' });
  });

  // Search & refresh (instant local filter + real POST meshes/search for >= 2 chars)
  $('btn-refresh').addEventListener('click', () => {
    state.serverSearchActive = false;
    $('nav-search-input').value = '';
    state.filter = '';
    requestAllMeshes(false);
  });
  let searchTimer = null;
  let serverSearchTimer = null;
  $('nav-search-input').addEventListener('input', (e) => {
    const val = e.target.value;
    clearTimeout(searchTimer);
    clearTimeout(serverSearchTimer);
    searchTimer = setTimeout(() => {
      state.filter = val;
      renderLobby();
    }, 100);
    const trimmed = val.trim();
    if (trimmed.length >= 2 && !/^(rave:\/\/mesh\/)?[0-9a-f-]{36}$/i.test(trimmed)) {
      serverSearchTimer = setTimeout(() => {
        state.serverSearchActive = true;
        state.meshReqId += 1;
        send({ cmd: 'search_meshes', query: trimmed, reqId: state.meshReqId });
      }, 320);
    } else if (trimmed.length === 0 && state.serverSearchActive) {
      state.serverSearchActive = false;
      requestAllMeshes(false);
    }
  });
  $('nav-search-form').addEventListener('submit', (e) => {
    e.preventDefault();
    const raw = $('nav-search-input').value.trim();
    if (/^(rave:\/\/mesh\/)?[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/i.test(raw)) {
      send({ cmd: 'join_mesh', id: raw });
    } else if (raw.length >= 2) {
      state.serverSearchActive = true;
      state.meshReqId += 1;
      send({ cmd: 'search_meshes', query: raw, reqId: state.meshReqId });
    }
  });

  // Room controls
  $('btn-room-back').addEventListener('click', () => send({ cmd: 'leave_mesh' }));
  $('btn-room-chat-toggle').addEventListener('click', () => {
    state.chatVisible = !state.chatVisible;
    $('stage-room').classList.toggle('chat-hidden', !state.chatVisible);
    $('btn-room-chat-toggle').classList.toggle('selected', state.chatVisible);
    $('btn-room-chat-toggle').setAttribute('aria-pressed', state.chatVisible ? 'true' : 'false');
  });
  $('btn-members-toggle').addEventListener('click', () => {
    state.membersOpen = !state.membersOpen;
    $('room-members-panel').classList.toggle('hidden', !state.membersOpen);
    $('btn-members-toggle').setAttribute('aria-expanded', state.membersOpen ? 'true' : 'false');
  });
  $('btn-copy-invite').addEventListener('click', async () => {
    const link = state.room?.meshId ? `rave://mesh/${state.room.meshId}` : '';
    if (!link) return;
    try {
      await navigator.clipboard.writeText(link);
      showToast('Ссылка комнаты скопирована', 'ok');
    } catch {
      send({ cmd: 'copy_text', text: link });
    }
  });
  $('btn-vo-open').addEventListener('click', () => {
    if (state.room?.videoUrl) send({ cmd: 'open_external', url: state.room.videoUrl });
  });
  $('btn-play').addEventListener('click', () => {
    if (!state.room) return;
    send({ cmd: 'set_playback', posMs: state.room.posMs || 0, play: !state.room.play });
  });
  $('btn-fullscreen').addEventListener('click', () => {
    document.body.classList.toggle('room-fullscreen');
  });
  document.querySelector('.player-timeline').addEventListener('click', (e) => {
    if (!state.room || state.room.role !== 'host' || !state.room.durMs) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / Math.max(1, rect.width)));
    const targetMs = Math.round(ratio * state.room.durMs);
    send({ cmd: 'set_playback', posMs: targetMs, play: !!state.room.play });
  });
  // Emoji quick picker
  const EMOJIS = ['😂', '❤️', '🔥', '😭', '👍', '😍', '😎', '🤯', '👀', '✨', '💀', '🎬', '🍿', '🎉'];
  const emojiPop = $('emoji-popover');
  emojiPop.innerHTML = EMOJIS.map((em) => `<button type="button" class="emoji-item" data-em="${em}">${em}</button>`).join('');
  $('btn-emoji').addEventListener('click', (e) => {
    e.stopPropagation();
    emojiPop.classList.toggle('hidden');
  });
  emojiPop.addEventListener('click', (e) => {
    const btn = e.target.closest('.emoji-item');
    if (!btn) return;
    const inp = $('chat-input');
    inp.value = `${inp.value}${btn.dataset.em}`;
    inp.focus();
    updateChatSendBtn();
  });
  document.addEventListener('click', (e) => {
    if (!e.target.closest('#emoji-popover, #btn-emoji')) emojiPop.classList.add('hidden');
  });

  // Outgoing throttled typing activity
  const notifyTyping = (active) => {
    if (!state.room?.chatAccepting) return;
    send({ cmd: 'typing', active });
  };
  $('btn-reply-cancel').addEventListener('click', () => setReplyTarget(null));
  $('room-chat-list').addEventListener('click', async (e) => {
    const rxBtn = e.target.closest('[data-rx-msg]');
    if (rxBtn) {
      const msgDiv = rxBtn.closest('.chat-msg');
      const emoji = rxBtn.dataset.rxEmoji || '👍';
      if (msgDiv) {
        let strip = msgDiv.querySelector('.chat-rx-strip');
        if (!strip) {
          strip = document.createElement('div');
          strip.className = 'chat-rx-strip';
          msgDiv.querySelector('.chat-msg-body')?.appendChild(strip);
        }
        const existing = [...strip.querySelectorAll('.chat-rx-pill')].find((p) => p.dataset.emoji === emoji);
        if (existing) existing.remove();
        else {
          const pill = document.createElement('button');
          pill.type = 'button';
          pill.className = 'chat-rx-pill';
          pill.dataset.emoji = emoji;
          pill.textContent = emoji;
          pill.addEventListener('click', () => pill.remove());
          strip.appendChild(pill);
        }
      }
      return;
    }
    const rBtn = e.target.closest('[data-reply-ext]');
    if (rBtn) {
      setReplyTarget({
        extId: rBtn.dataset.replyExt,
        name: rBtn.dataset.replyName,
        text: rBtn.dataset.replyText,
      });
      return;
    }
    const cBtn = e.target.closest('[data-copy-text]');
    if (cBtn) {
      const txt = cBtn.dataset.copyText || '';
      try {
        await navigator.clipboard.writeText(txt);
        showToast('Сообщение скопировано', 'ok');
      } catch {
        send({ cmd: 'copy_text', text: txt });
      }
    }
  });

  $('chat-input').addEventListener('input', () => {
    updateChatSendBtn();
    const hasText = $('chat-input').value.trim().length > 0;
    if (state.room?.meshId) saveRoomDraft(state.room.meshId, $('chat-input').value);
    clearTimeout(state.typingStopTimer);
    if (hasText) {
      const now = Date.now();
      if (now - state.lastTypingSent > 3000) {
        state.lastTypingSent = now;
        notifyTyping(true);
      }
      state.typingStopTimer = setTimeout(() => {
        state.lastTypingSent = 0;
        notifyTyping(false);
      }, 3500);
    } else if (state.lastTypingSent > 0) {
      state.lastTypingSent = 0;
      notifyTyping(false);
    }
  });
  $('chat-form').addEventListener('submit', (e) => {
    e.preventDefault();
    const text = $('chat-input').value.trim();
    if (!text) return;
    clearTimeout(state.typingStopTimer);
    state.lastTypingSent = 0;
    emojiPop.classList.add('hidden');
    const replyId = state.replyTarget?.extId || null;
    setReplyTarget(null);
    if (state.room?.meshId) saveRoomDraft(state.room.meshId, '');
    send({ cmd: 'send_chat', text, ...(replyId ? { replyId } : {}) });
    $('chat-input').value = '';
    updateChatSendBtn();
  });

  send({ cmd: 'init' });
})();
