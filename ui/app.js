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
    createProvider: 'youtube',
    dmThreads: [],
    activeDmThreadId: null,
    dmMessages: [],
    lastDmSig: '',
    dmLastSeenByThread: {},
    dmUnreadCount: 0,
    dmInFlight: false,
    dmMsgInFlight: false,
    dmBackoffUntil: 0,
    activeChip: 'all',
    lobbySort: 'default',
    historyItems: [],
    historyLoading: false,
    historyError: null,
    resumeMap: {},
    pendingResumeSeek: null,
    lastResumeSaveAt: 0,
    historyAutoFetched: false,
    pendingUpdate: null,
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
    playerVolume: 1,
    playerMuted: false,
    localMutedUids: new Set(),
    ecoMode: false,
    favorites: [],
    serverLikes: [],
    recents: [],
    lastReadSent: {},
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
    roomQueue: [],
    activeSpeakerUid: null,
    activeSpeakerTimer: null,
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

  const CROWN_SVG = `<svg class="crown" viewBox="0 0 100 100" aria-hidden="true"><g fill="#ffc936"><path d="M67.5,9.2c0.1-0.1,0.1-0.1,0.2-0.2c2.1-2,2.1-5.4,0-7.4c-2-2.1-5.4-2.1-7.4,0c-2.1,2-2.1,5.4,0,7.4c1,1.1,2.4,1.6,3.8,1.6l0.3,26.1L19.7,18.3c0.8-1.9,0.4-4.2-1.1-5.7c-2-2.1-5.4-2.1-7.4,0c-2.1,2-2.1,5.4,0,7.4c1.5,1.6,3.8,1.9,5.7,1.2l18.9,45.7l-24.9-0.1c0-1.3-0.5-2.7-1.5-3.7c-2-2.1-5.4-2.1-7.4,0c-2.1,2-2.1,5.4,0,7.4c2,2.1,5.4,2.1,7.4,0c0,0,0.1-0.1,0.1-0.1l21.7,20.4c13.6-24.6,34.7-44,59.8-55.5L67.5,9.2z"/><path d="M40.9,100c13.7-23.6,34.1-42.9,58.7-55l-5.8-6.5c-24.5,12.6-45.1,32-59.2,55.6L40.9,100z"/></g></svg>`;
  const CHEVRON_SVG = `<svg class="section-chevron" viewBox="0 0 16 16" aria-hidden="true"><path d="M4 6l4 4 4-4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
  const ICO_MAIL = '<svg viewBox="-10 -10 120 120" fill="currentColor" aria-hidden="true"><path d="M10,0h80c5.5,0,10,4.4,10,9.9c0,0,0,0,0,0.1v90L80,80H10c-5.5,0-10-4.4-10-9.9c0,0,0,0,0-0.1V10 C0,4.5,4.4,0,10,0C10,0,10,0,10,0z M70,60h10V50H70V60z M70,45h10V35H70V45z M70,30h10V20H70V30z M35,60h25V50H35V60z M20,45h40V35 H20V45z M20,30h40V20H20V30z"/></svg>';
  const ICO_CLOSE = '<svg viewBox="-10 -10 120 120" fill="currentColor" aria-hidden="true"><path d="M98.1,87.2c2.7,2.7,2.4,7.3-0.6,10.3C96,99.1,94,100,91.8,100c-1.7,0-3.4-0.6-4.6-1.9L50,60.9L12.8,98.1 c-1.2,1.2-2.9,1.9-4.6,1.9C6,100,4,99.1,2.5,97.5c-3-3-3.3-7.6-0.6-10.3L39.1,50L1.9,12.8c-2.7-2.7-2.4-7.3,0.6-10.3 C4,0.9,6,0.1,8.2,0c1.7,0,3.4,0.6,4.6,1.9L50,39.1L87.2,1.9C88.4,0.7,90.1,0,91.8,0C94,0,96,0.9,97.5,2.5c3,3,3.3,7.6,0.6,10.3 L60.9,50L98.1,87.2z"/></svg>';
  const ICO_CROWN_SM = '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"><path d="M3 14.5l1.2-8 4 3.5L10 5l1.8 5 4-3.5 1.2 8H3z"/></svg>';
  const ICO_REPLY = '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M8 6L4 10l4 4"/><path d="M4.5 10H12a4 4 0 0 1 4 4v1"/></svg>';
  const ICO_COPY = '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="7.5" y="7.5" width="9" height="9" rx="1.8"/><path d="M4.5 12.5H4a1.5 1.5 0 0 1-1.5-1.5V4A1.5 1.5 0 0 1 4 2.5h7A1.5 1.5 0 0 1 12.5 4v.5"/></svg>';
  const ICO_MUTE = '<svg viewBox="0 0 100 100" fill="currentColor" aria-hidden="true"> <g> <path d="M3.6,65.7h13.3l38.7-38.6V13c0-1.4-0.9-2.7-2.1-3.3c-1.3-0.6-2.8-0.4-3.9,0.6L25.8,30.9H3.6c-2,0-3.6,1.6-3.6,3.6v27.6 C0,64.1,1.6,65.7,3.6,65.7z"/> <path d="M90.1,15.5l9.9-9.8L94.3,0l-9.8,9.7c0,0,0,0,0,0l-4.1,4.1c0,0,0,0,0,0L75.2,19c0,0,0,0,0,0l-4,4c0,0,0,0,0,0l-6.4,6.4 c0,0,0,0,0,0l-3.9,3.9c0,0,0,0,0,0l-5.2,5.2v0L27,67l0,0L0,93.9l5.7,5.7l27.4-27.3l16.5,14.3c0.7,0.6,1.5,0.9,2.4,0.9 c0.5,0,1-0.1,1.5-0.3c1.3-0.6,2.1-1.9,2.1-3.3v-34l8.7-8.7c2.1,6.9,1.2,14.5-2.9,20.8c-1.1,1.7-0.7,3.9,1,5c0.6,0.4,1.3,0.6,2,0.6 c1.2,0,2.3-0.6,3-1.7c6-9.1,6.8-20.5,2.5-30.3l5.3-5.3C82,43.7,80.9,59.8,71.8,72c-1.2,1.6-0.8,3.9,0.8,5.1 c0.6,0.5,1.4,0.7,2.1,0.7c1.1,0,2.2-0.5,3-1.5C88.9,61.1,89.9,41.1,80.6,25l4.2-4.2C96.4,39.5,95.2,64,81.2,81.4 c-1.2,1.6-1,3.8,0.6,5.1c0.7,0.5,1.5,0.8,2.3,0.8c1.1,0,2.1-0.5,2.8-1.4c8.5-10.5,13.2-23.9,13.2-37.4 C100.1,36.8,96.6,25.3,90.1,15.5z"/> </g> </svg>';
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
    const srvLikes = (state.serverLikes || []).filter((h) => !q
      || (h.title || '').toLowerCase().includes(q)
      || (h.author || '').toLowerCase().includes(q)
      || (h.provider || '').toLowerCase().includes(q));
    if (items.length === 0 && srvLikes.length === 0) {
      sectionsEl.innerHTML = '';
      emptyEl.textContent = 'Избранное пусто — нажмите ★ на любой карточке или лайк в комнате';
      emptyEl.classList.remove('hidden');
      return;
    }
    emptyEl.classList.add('hidden');
    const likeCards = srvLikes.map((h) => {
      const safeThumb = safeHttpUrl(h.thumbnail);
      const thumbHtml = safeThumb
        ? `<img class="card-thumb" src="${esc(safeThumb)}" alt="" loading="lazy" decoding="async" />`
        : `<div class="card-thumb-fallback">${PLAY_SVG_SM}</div>`;
      const sub = [h.author, h.provider ? h.provider.toUpperCase() : ''].filter(Boolean).join(' · ') || 'Лайк Rave';
      return `<div class="room-card history-card" role="button" tabindex="0" data-history-url="${esc(h.url)}" data-history-provider="${esc(h.provider || '')}">
        <div class="card-left">
          ${thumbHtml}
          <button type="button" class="history-del-btn" data-del-like-id="${esc(h.id)}" title="Удалить лайк" aria-label="Удалить лайк">${ICO_CLOSE}</button>
          ${providerBadgeHtml(h.provider, false)}
          <div class="card-join-cue" aria-hidden="true">${PLAY_SVG_SM}</div>
        </div>
        <div class="card-right">
          <div class="card-title-box">
            <div class="card-title">${esc(h.title)}</div>
            <div class="card-meta-line">${esc(sub)}</div>
          </div>
          <div class="card-meta-line">${parseYouTubeId(h.url) ? 'Создать комнату' : 'Открыть в браузере'}</div>
        </div>
      </div>`;
    }).join('');
    const favCards = items.map((h) => {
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
    const outSections = [];
    if (srvLikes.length) {
      outSections.push(`<section data-section="likes"><div class="lobby-section-header"><span>Понравившиеся в Rave</span><span class="section-count">${srvLikes.length}</span></div><div class="lobby-grid">${likeCards}</div></section>`);
    }
    if (items.length) {
      outSections.push(`<section data-section="favorites"><div class="lobby-section-header"><span>Закладки</span><span class="section-count">${items.length}</span></div><div class="lobby-grid">${favCards}</div></section>`);
    }
    sectionsEl.innerHTML = outSections.join('');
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
        const sinkId = localStorage.getItem('rave_audio_out') || '';
        if (sinkId && typeof audio.setSinkId === 'function') {
          audio.setSinkId(sinkId).catch(() => {});
        }
        audio.srcObject = new MediaStream([ev.track]);
        bin.appendChild(audio);
        const cid = (state.rtcPendingConsumerIds && state.rtcPendingConsumerIds.shift()) || ev.track.id;
        const mappedUid = state.rtcConsumerUidMap?.get(String(cid)) || 0;
        if (mappedUid) {
          audio.dataset.uid = String(mappedUid);
          if (state.localMutedUids.has(mappedUid)) audio.muted = true;
        }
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
    if (!state.rtcConsumerUidMap) state.rtcConsumerUidMap = new Map();
    const cUid = Number(consumer.peerId || consumer.appData?.peerId || (typeof consumer.appData?.userId === 'number' ? consumer.appData.userId : 0)) || 0;
    if (cUid) state.rtcConsumerUidMap.set(String(consumer.id), cUid);
    state.rtcPendingConsumerIds.push(String(consumer.id));
    await ensureRtcRecvTransport(consumer.rtpParameters || null);
    await rtcRpc('resumeConsumer', { consumerId: consumer.id });
  }
  const ICON_PLAY = '<path d="M6.5 4.5l10 5.5-10 5.5z" fill="currentColor"/>';
  const ICON_PAUSE = '<rect x="5.5" y="4.5" width="3.5" height="11" rx="1" fill="currentColor"/><rect x="11" y="4.5" width="3.5" height="11" rx="1" fill="currentColor"/>';
  const PLAY_SVG_SM = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5 3.5l8 4.5-8 4.5z" fill="currentColor"/></svg>';
  const PAUSE_SVG_SM = '<svg viewBox="0 0 16 16" aria-hidden="true"><rect x="4" y="3.5" width="3" height="9" rx="0.8" fill="currentColor"/><rect x="9" y="3.5" width="3" height="9" rx="0.8" fill="currentColor"/></svg>';

  const BADGE_SVGS = {"youtube":"<svg aria-hidden=\"true\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-10 -10 120 120\"> <g fill=\"currentColor\"> <path d=\"M99,30.1c0,0-1-6.9-3.9-9.9c-3.8-3.9-8-4-10-4.2c-14-1-35.1-1-35.1-1l0,0c0,0-20.9,0-35.1,1 c-1.9,0.2-6.3,0.4-10,4.2c-3,3-3.9,9.9-3.9,9.9s-1,8.1-1,16.1v7.5c0,8,1,16.1,1,16.1s1,6.9,3.9,9.9c3.8,3.9,8.7,3.8,11,4.2 c8,0.9,34.1,1.1,34.1,1.1s20.9,0,35.1-1c1.9-0.1,6.2-0.1,10-4.2c3-3,3.9-9.9,3.9-9.9s1-8,1-16.1v-7.5 C100.1,38.2,99,30.1,99,30.1z M39.6,63V34.8l27.1,14.1L39.6,63z\"/> </g> </svg>","vk":"<svg aria-hidden=\"true\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-10 -10 120 120\"> <g fill=\"currentColor\"> <path d=\"M93.2,7c-7.1-7-18.4-7-41-7h-4c-22.6,0-33.9,0-41,7c-7,7.1-7,18.4-7,41v4c0,22.6,0,33.9,7,41c7.1,7,18.4,7,41,7 h4c22.6,0,33.9,0,41-7c7-7.1,7-18.4,7-41v-4C100.2,25.4,100.2,14.1,93.2,7z M71.8,70.8c-2.5-7.9-8.9-14-17.2-14.9v14.9h-1.3 c-22.8,0-35.8-15.6-36.3-41.6h11.5c0.4,19.1,8.8,27.1,15.4,28.8V29.2h10.8v16.4c6.6-0.7,13.5-8.2,15.8-16.5h10.7 c-0.9,4.3-2.6,8.3-5.1,11.9c-2.5,3.6-5.7,6.6-9.5,8.9c4.2,2.1,7.8,5,10.8,8.6c2.9,3.6,5.1,7.8,6.3,12.3H71.8z\"/> </g> </svg>","rutube":"<svg aria-hidden=\"true\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-10 -10 120 120\"> <g fill=\"currentColor\"> <path d=\"M74.96,54.57c1.47-2.02,2.21-5.25,2.21-9.56v-3.37c0-2.56-.27-4.58-.74-6.13-.47-1.55-1.27-2.9-2.41-4.11-1.21-1.14-2.54-1.95-4.15-2.49-1.61-.47-3.62-.74-6.09-.74H23.6v44.93h11.18v-14.62h21.43l9.78,14.62h12.52l-10.78-14.68c3.35-.54,5.76-1.82,7.23-3.84ZM65.99,45.21c0,1.35-.34,2.22-.87,2.69-.54.47-1.61.67-3.15.67h-27.19v-10.51h27.19c1.54,0,2.61.27,3.15.74.54.47.87,1.35.87,2.63v3.77Z\"/> <circle cx=\"81.01\" cy=\"23.17\" r=\"4.99\"/> <path d=\"M61.97,38.07h-27.19v10.51h27.19c1.54,0,2.61-.2,3.15-.67.54-.47.87-1.35.87-2.69v-3.77c0-1.28-.34-2.15-.87-2.63-.54-.47-1.61-.74-3.15-.74Z\"/> <path d=\"M71.48,0H28.52C8.28,0,.88,7.54.88,28.14v43.73c0,20.6,7.4,28.14,27.64,28.14h42.95c20.24,0,27.65-7.54,27.65-28.14V28.14c0-20.6-7.4-28.14-27.64-28.14ZM65.99,73.09l-9.78-14.62h-21.43v14.62h-11.18V28.16h40.18c2.48,0,4.49.27,6.09.74,1.61.54,2.95,1.35,4.15,2.49,1.14,1.21,1.94,2.56,2.41,4.11.47,1.55.74,3.57.74,6.13v3.37c0,4.31-.74,7.54-2.21,9.56-1.47,2.02-3.88,3.3-7.23,3.84l10.78,14.68h-12.52ZM81.01,28.17c-2.76,0-4.99-2.23-4.99-4.99s2.23-4.99,4.99-4.99,4.99,2.23,4.99,4.99-2.23,4.99-4.99,4.99Z\"/> </g> </svg>","vimeo":"<svg aria-hidden=\"true\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-10 -10 120 120\"> <g fill=\"currentColor\"> <path d=\"M99.9,26.8c-0.4,9.8-7.2,23-20.4,40C65.9,84.4,54.4,93.2,45,93.2c-5.8,0-10.7-5.4-14.8-16.2 c-2.7-9.8-5.4-19.8-8.1-29.6c-3-10.7-6.2-16.2-9.7-16.2c-0.8,0-3.3,1.6-7.8,4.7L0,30c4.9-4.3,9.8-8.7,14.6-13 c6.6-5.7,11.5-8.7,14.9-9.1c7.8-0.8,12.6,4.6,14.3,16c1.9,12.3,3.3,20,4,22.9c2.3,10.2,4.7,15.3,7.4,15.3c2.1,0,5.3-3.3,9.4-9.9 c4.2-6.6,6.4-11.6,6.8-15.1c0.6-5.7-1.7-8.5-6.8-8.5c-2.6,0-5.1,0.6-7.4,1.7C62.1,14.2,71.5,6.4,85.4,6.8 C95.7,7,100.6,13.7,99.9,26.8L99.9,26.8z\"/> </g> </svg>","twitch":"<svg aria-hidden=\"true\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-10 -10 120 120\"> <g fill=\"currentColor\"> <path d=\"M9,0L2.2,17.2v70.1h23.9V100h13.4l12.7-12.7h19.4l26.1-26.1V0H9z M88.8,56.7L73.9,71.6H50L37.3,84.3V71.6H17.2 V9h71.6L88.8,56.7L88.8,56.7z M73.9,26.1v26.1h-9V26.1H73.9z M50,26.1v26.1h-9V26.1H50z\"/> </g> </svg>","soundcloud":"<svg aria-hidden=\"true\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-10 -10 120 120\"> <g fill=\"currentColor\"> <path d=\"M13.09,20.89c-.32,0-.56.24-.6.6l-.92,11.18.92,10.82c.04.32.28.6.6.6s.56-.24.6-.6l1.04-10.82-1.04-11.18c-.04-.36-.32-.6-.6-.6Z\"/> <path d=\"M17.16,21.61c-.36,0-.68.28-.68.68l-.84,10.38.84,10.9c.04.4.32.68.68.68s.64-.28.68-.68l.96-10.9-.96-10.38c-.04-.4-.32-.68-.68-.68Z\"/> <path d=\"M5.03,23.05c-.2,0-.4.16-.44.4l-1,9.18,1,8.98c.04.24.2.4.44.4.2,0,.4-.16.44-.4l1.16-8.98-1.16-9.18c-.08-.2-.24-.4-.44-.4Z\"/> <path d=\"M1.23,26.56c-.2,0-.4.16-.4.4l-.76,5.71.76,5.59c.04.24.2.4.4.4s.36-.16.4-.4l.88-5.59-.88-5.67c-.04-.24-.2-.44-.4-.44h0Z\"/> <path d=\"M25.43,11.07c-.48,0-.84.36-.88.84l-.76,20.76.76,10.86c.04.48.4.84.88.84s.84-.36.88-.84l.84-10.86-.84-20.76c-.04-.48-.44-.84-.88-.84Z\"/> <path d=\"M9.02,21.25c-.28,0-.48.2-.52.52l-.96,10.9.96,10.5c.04.28.24.52.52.52s.48-.2.52-.48l1.08-10.5-1.08-10.9c-.04-.32-.24-.56-.52-.56Z\"/> <path d=\"M21.27,15.02c-.4,0-.76.32-.76.76l-.8,16.89.8,10.9c.04.44.36.76.76.76s.76-.32.76-.76l.92-10.9-.92-16.89c0-.44-.36-.76-.76-.76Z\"/> <path d=\"M46.62,5.4c-.72,0-1.28.56-1.28,1.28l-.48,25.95.48,10.42c0,.72.6,1.28,1.28,1.28.72,0,1.28-.6,1.28-1.28l.56-10.42-.56-25.95c.04-.68-.56-1.28-1.28-1.28Z\"/> <path d=\"M29.58,9.23c-.52,0-.92.4-.96.96l-.72,22.48.72,10.74c0,.52.44.92.96.92s.92-.4.96-.96l.8-10.74-.8-22.48c0-.48-.44-.92-.96-.92Z\"/> <path d=\"M89.7,19.26c-1.72,0-3.35.36-4.87.96C83.83,8.88,74.33.01,62.75.01c-2.83,0-5.59.56-8.02,1.52-.96.36-1.2.76-1.2,1.48v39.88c0,.76.6,1.4,1.36,1.48h34.85c6.95,0,12.58-5.63,12.58-12.58-.04-6.91-5.67-12.53-12.62-12.53h0Z\"/> <path d=\"M50.93,2.97c-.76,0-1.36.64-1.4,1.4l-.56,28.3.56,10.26c0,.76.64,1.36,1.4,1.36s1.36-.64,1.4-1.4l.6-10.3-.6-28.3c-.04-.68-.64-1.32-1.4-1.32Z\"/> <path d=\"M33.81,8.4c-.56,0-1,.44-1.04,1.04l-.64,23.23.64,10.66c0,.56.48,1.04,1.04,1.04s1-.44,1.04-1.04l.72-10.66-.72-23.23c-.04-.6-.48-1.04-1.04-1.04Z\"/> <path d=\"M38.04,8.92c-.6,0-1.12.48-1.12,1.12l-.6,22.64.6,10.58c0,.64.52,1.12,1.12,1.12s1.12-.48,1.12-1.12l.68-10.58-.68-22.64c0-.64-.48-1.12-1.12-1.12Z\"/> <path d=\"M42.31,9.63c-.68,0-1.2.52-1.2,1.2l-.56,21.84.56,10.5c0,.68.56,1.2,1.2,1.2.68,0,1.2-.52,1.2-1.2l.6-10.5-.6-21.84c0-.64-.52-1.2-1.2-1.2Z\"/> </g> </svg>","netflix":"<svg aria-hidden=\"true\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-10 -10 120 120\"> <g fill=\"currentColor\"> <path d=\"M22.4,0l19.8,56.1l0,0l1.6,4.4c8.7,24.6,13.4,37.8,13.4,37.8s1.3,0.1,2.9,0.2c4.8,0.2,10.8,0.8,15.3,1.3 c1,0.1,1.9,0.2,2,0.1L57.8,44.3L56,39.1L45.9,10.6c-1.9-5.4-3.5-10-3.6-10.2L42.2,0H22.4L22.4,0z M57.9,0.1v22.1v22.1L56,39.1l0,0 l-2.4,49.2c2.3,6.5,3.6,10,3.6,10s1.3,0.1,2.9,0.2c4.8,0.2,10.8,0.8,15.3,1.3c1,0.1,1.9,0.2,2,0.1s0.1-22.6,0.1-50V0L57.9,0.1 L57.9,0.1z M22.4,0v50c0,27.5,0,50,0.1,50c0,0,1.7-0.1,3.8-0.4c2-0.3,4.9-0.5,6.3-0.7c2.2-0.2,8.6-0.6,9.4-0.6 c0.2,0,0.2-1.1,0.3-21.2V55.9l1.6,4.4l0.5,1.6l2.4-49.2L46,10.5L42.3,0.4L42.2,0H22.4z\"/> </g> </svg>","prime":"<svg aria-hidden=\"true\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-10 -10 120 120\"> <g fill=\"currentColor\"> <path d=\"M59.1,29.5c-2.4,0.2-5.2,0.4-8,0.8c-4.3,0.6-8.6,1.3-12.1,3C32.2,36,27.5,42,27.5,50.8 c0,11,7.1,16.6,16,16.6c2.6,0,5.1-0.3,7.6-0.9c3.5-1.1,6.5-3.2,10.1-6.9c2.1,2.8,2.6,4.1,6.1,7.1c0.8,0.4,1.8,0.3,2.6-0.2 c2.2-1.9,6.1-5.2,8.2-7.1c0.8-0.7,0.9-2,0.2-2.8c-2.1-2.6-4.1-4.9-4.1-9.9V29.9c0-7.1,0.6-13.6-4.7-18.5C65.3,7.5,58.6,6,53.4,6 h-2.2c-9.5,0.6-19.5,4.7-21.8,16.4c-0.3,0.9,0.3,1.9,1.2,2.2c0.1,0,0.2,0,0.3,0.1L41.3,26c1-0.2,1.7-1,1.9-2.1 c0.9-4.1,4.3-6.1,8-6.5h0.7c2.3-0.1,4.5,1,6,2.8c1.5,2.2,1.3,5.2,1.3,7.8L59.1,29.5z M57.1,51.7c-1.2,2.4-3.3,4.2-6,4.9 c-0.4,0-0.9,0.2-1.5,0.2c-4.1,0-6.5-3.2-6.5-7.8c0-6,3.5-8.8,8-10.1c2.6-0.5,5.3-0.8,8-0.7v2.2C59.1,44.6,59.3,48,57.1,51.7 L57.1,51.7z M100,77.6v0.6c-0.1,3.6-2,10.6-6.6,14.5C92.5,93.4,91.6,93,92,92c1.3-3.2,4.4-10.7,2.9-12.5c-1-1.3-5.2-1.2-8.7-0.9 c-1.6,0.2-3,0.3-4.1,0.5c-1,0.1-1.2-0.8-0.2-1.5c1.3-0.9,2.8-1.6,4.4-2.1c5.8-1.7,12.4-0.7,13.4,0.4C99.9,76.4,100,77,100,77.6z M90.4,84.7c-1.3,1-2.7,1.9-4.1,2.7c-10.6,6.4-24.4,9.7-36.3,9.7C31.7,97.2,14,90.5,0.5,78.2c-1.1-0.9-0.2-2.2,1.1-1.5 c15,8.6,32.1,13.2,49.4,13.2c12,0,24-2.3,35.2-6.7c0.8-0.3,1.7-0.7,2.5-1C90.6,81.3,92.2,83.4,90.4,84.7L90.4,84.7z\"/> </g> </svg>","hbo":"<svg aria-hidden=\"true\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-10 -10 120 120\"> <g fill=\"currentColor\"> <path d=\"M73.3,17.2c-2,0.3-3.7,0.8-5.3,1.7c-2.6,1.4-5.1,3.8-6.5,6.3L61,26.1l-0.1-0.7c-0.3-2.9-2.8-6.1-5.7-7.3 c-1.4-0.6-1.5-0.6-9.8-0.6h-7.7v15.9v15.9h7.6c8.3,0,7.9,0,9.7-0.7c3.1-1.2,5.5-4.4,5.9-7.4l0.1-0.7l0.4,0.7 c0.8,1.4,1.5,2.3,2.8,3.6c1.9,1.9,3.7,3,6.1,3.9c1.7,0.6,2.7,0.7,5.1,0.7c2.3,0,3.3-0.1,5.1-0.7c4.9-1.6,8.9-5.7,10.4-10.8 c0.6-1.9,0.6-2.4,0.6-4.8s-0.1-3.3-0.8-5.2c-1.7-4.9-6-9.1-11-10.3C77.8,17.1,75.1,16.9,73.3,17.2z M50.8,24.7 c0.7,0.2,1.4,0.9,1.6,1.7c0.4,1.2-0.1,2.5-1,3.2L51,29.9h-2.5L46,30v-2.6c0-1.4,0-2.7,0.1-2.7C46.2,24.5,50.3,24.6,50.8,24.7z M77.6,25.4c0.9,0.2,2.4,1,3.1,1.6c1.2,1,2.3,2.7,2.7,4.3c0.2,1,0.2,2.9-0.1,4c-0.4,1.5-1.4,3.1-2.6,4.1C80,40,78.5,40.8,77.5,41 c-1,0.3-3.1,0.2-4,0c-2.3-0.6-4.2-2.2-5.2-4.3c-0.5-1.1-0.7-1.8-0.8-3.1c-0.2-4.1,2.4-7.5,6.5-8.4C74.7,25.1,76.7,25.1,77.6,25.4z M59.3,33.4v2.1l-0.5-0.6c-0.6-0.6-1.6-1.3-2.1-1.5l-0.3-0.1l0.9-0.4c0.5-0.2,1.1-0.7,1.5-0.9c0.3-0.3,0.6-0.5,0.6-0.5 C59.3,31.3,59.3,32.3,59.3,33.4z M51.3,36.8c0.8,0.4,1.3,1.3,1.3,2.4c0,0.7,0,0.9-0.3,1.4c-0.2,0.4-0.5,0.7-0.8,0.9L51,41.8h-2.5 H46v-2.7v-2.6h2.4C50.7,36.6,50.9,36.6,51.3,36.8z\"/> <path d=\"M73.9,27c-2.2,0.6-4,2.4-4.6,4.6c-0.2,0.8-0.2,2.4,0,3.2c0.5,2,2.2,3.8,4.1,4.4c0.9,0.3,2.6,0.4,3.5,0.2 c2.4-0.6,4.2-2.5,4.7-4.8c0.7-3.4-1.3-6.7-4.7-7.6C76.3,26.8,74.7,26.8,73.9,27z\"/> <path d=\"M12.8,33.4v15.9h4.4h4.4v-6.2V37h2.8h2.8v6.2v6.2h4.3h4.3V33.5v-16h-4.3h-4.3v5.9v5.9h-2.8h-2.8v-5.9v-5.9h-4.5h-4.5 L12.8,33.4z\"/> <path d=\"M10.3,52.1c-5.4,0.5-9,3.7-10.1,8.8C0,61.7,0,62.4,0,71.3v9.5l0.3,0.5c0.6,1.2,1.4,1.5,3.7,1.5c1.5,0,1.6,0,1.7-0.2 c0.1-0.1,0.1-3.5,0.1-10.1c0-9.6,0-9.9,0.2-10.7c0.6-2.4,2.5-3.8,5.2-4c2.9-0.1,5.1,1.3,5.9,3.9c0.1,0.5,0.2,1.6,0.2,9.8l0.1,9.2 l0.2,0.4c0.3,0.6,0.8,1.1,1.3,1.3c0.3,0.2,0.7,0.2,2.1,0.2c1.5,0,1.7,0,1.9-0.1c0.1-0.1,0.2-1.8,0.2-10.4V62l0.3-0.7 c0.6-1.5,1.7-2.6,3.1-3.1c1-0.4,2.8-0.5,3.8-0.2c2.1,0.5,3.4,1.8,4,3.9c0.2,0.5,0.2,1.5,0.2,9.8l0.1,9.2l0.3,0.5 c0.4,0.6,1,1.1,1.6,1.3c0.6,0.2,3.5,0.1,3.6,0s0.1-2.8,0.1-10.8c0-11.6,0-10.9-0.6-12.7c-1.4-4.1-4.8-6.6-9.6-7.1 c-3.5-0.3-7.2,0.8-9.3,2.9l-0.5,0.5L19.6,55c-0.3-0.3-0.8-0.7-1.1-0.9C16.4,52.6,13.2,51.8,10.3,52.1z\"/> <path d=\"M54,52.1c-1.3,0.2-2.9,0.6-3.9,1c-4.5,1.9-7.4,5.9-8.2,11.4c-0.2,1.3-0.2,4.3,0,5.7c0.7,5.4,3.3,9.4,7.5,11.4 c2.1,1,4.2,1.5,6.9,1.4c1.6-0.1,3-0.3,4.2-0.7c0.9-0.3,2.4-1,3.1-1.5c0.3-0.2,0.6-0.4,0.6-0.4s0.1,0.2,0.1,0.4 c0.2,0.8,1,1.6,1.9,1.8c0.2,0.1,1.1,0.1,2.1,0.1c1.6,0,1.7,0,1.8-0.2c0.1-0.1,0.1-5,0.1-15c0-13.3,0-14.8-0.2-14.9 c-0.1-0.1-0.4-0.2-1.3-0.2c-1.9,0-2.7,0.4-3.4,1.7c-0.2,0.4-0.5,0.7-0.5,0.7s-0.3-0.1-0.5-0.3c-0.9-0.7-2.4-1.5-3.8-2 C58.6,52.1,55.8,51.8,54,52.1z M57.3,57.9c1.8,0.4,3,1,4.3,2.3c1.6,1.7,2.5,4.2,2.5,7.2c0,1.5-0.1,2.5-0.5,3.7 c-1.1,3.8-4,6.1-7.9,6.1c-1.9,0-3.5-0.5-5-1.6c-1.7-1.3-2.9-3.6-3.3-6.3c-0.5-3.8,0.6-7.4,2.8-9.4C52.1,58.1,54.7,57.4,57.3,57.9z\" /> <path d=\"M71.4,52.6c0,0.1,0.1,0.4,0.3,0.7c1.2,1.7,8.8,13,9,13.3c0.1,0.2,0.2,0.6,0.2,1c0,0.6-0.1,0.7-0.4,1.2 c-0.2,0.3-2.1,3.2-4.2,6.3c-2.1,3.2-4.1,6.1-4.4,6.5c-0.3,0.5-0.5,0.8-0.5,0.9c0.1,0.1,0.8,0.1,3.1,0.1c3.4,0,3.4,0,4.2-0.8 c0.3-0.2,1.5-2,3-4.2c2.5-3.8,3.1-4.4,3.7-4.5c0.5-0.1,1,0.1,1.4,0.5c0.2,0.2,1.5,2.1,2.9,4.1c1.4,2.1,2.7,3.9,2.9,4.1 c0.2,0.2,0.6,0.4,0.8,0.5c0.4,0.2,0.7,0.2,3.5,0.2c2.6,0,3,0,3-0.1s-0.2-0.5-0.6-1.1c-2.6-3.7-8.5-12.6-8.7-13 c-0.3-0.6-0.3-1.3,0-1.8c0.1-0.2,2-3,4.1-6.2c2.2-3.2,4.2-6.2,4.6-6.8c0.4-0.5,0.6-1,0.6-1.1s-1-0.1-3-0.1h-3l-0.6,0.3 c-0.3,0.2-0.7,0.4-0.9,0.6c-0.2,0.2-1.4,1.9-2.7,3.9c-2.9,4.3-2.9,4.3-3.5,4.6s-1.1,0.2-1.6-0.3c-0.2-0.2-1.5-2-2.9-4.1 c-1.4-2-2.7-3.9-2.9-4.1c-0.9-0.9-1-0.9-4.4-0.9C71.9,52.5,71.4,52.5,71.4,52.6z\"/> </g> </svg>","max":"<svg aria-hidden=\"true\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-10 -10 120 120\"> <g fill=\"currentColor\"> <path d=\"M15.8,36.8c-2.7,0-5.5,1.2-9.1,3.9v-3.2H0v26h7.1V47.3c3.1-2.5,4.5-3.2,5.7-3.2c1.4,0,2.3,0.9,2.3,3v16.4h7.1 V47.3c3.1-2.4,4.5-3.2,5.7-3.2c1.4,0,2.3,0.9,2.3,3v16.4h7.1V44.6c0-5.8-3.3-7.8-6.5-7.8c-2.7,0-5.5,1.1-9.1,3.9 C20.6,37.8,18.1,36.8,15.8,36.8z M52,36.8c-7.1,0-13,6.1-13,13.7s5.9,13.7,13,13.7c3.5,0,6.5-1.3,8.9-4.1v3.4h6.8v-26h-6.8v3.4 C58.5,38.1,55.5,36.8,52,36.8z M68.9,37.5c2.9,4.6,6.3,8.7,10.2,12.8c-3.9,4.3-7.2,8.7-10.2,13.2h8.6c2-3.3,4.3-6.3,7-9.1 c2.6,2.8,4.8,5.8,6.8,9.1h8.7c-3-4.5-6.2-8.9-10.1-13.2C93.7,46.2,97,42,100,37.5h-8.5c-2.1,3.3-4.4,6.1-7,8.8 c-2.6-2.7-4.9-5.5-7-8.8H68.9z M53.1,42.8c4.2,0,7.7,3.4,7.7,7.7s-3.4,7.7-7.7,7.7s-7.7-3.4-7.7-7.7S48.8,42.8,53.1,42.8z M53.1,44.6c-3.2,0-5.9,2.6-5.9,5.9s2.6,5.9,5.9,5.9c3.2,0,5.9-2.6,5.9-5.9S56.3,44.6,53.1,44.6z\"/> </g> </svg>","crunchyroll":"<svg aria-hidden=\"true\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-10 -10 120 120\"> <g fill=\"currentColor\"> <path d=\"M12.1,55.99c-.02-24.27,19.64-43.97,43.91-43.99,23.14-.02,42.33,17.9,43.89,40.99l.1-2.95C100.02,22.42,77.65.02,50.04,0,22.42-.02.02,22.35,0,49.96c-.02,27.61,22.35,50.02,49.96,50.04,1.13,0,2.26-.04,3.39-.11-23-1.4-41.25-20.5-41.25-43.9h0Z\"/> <path d=\"M79.95,56.64c-9.44,0-17.09-7.67-17.09-17.11,0-7.22,4.54-13.66,11.34-16.09-18.33-9.65-41-2.62-50.65,15.71-9.65,18.33-2.62,41,15.71,50.65,18.33,9.65,41,2.62,50.65-15.71,3.93-7.46,5.23-16.02,3.69-24.3-3.22,4.31-8.27,6.85-13.65,6.85Z\"/> </g> </svg>","tubi":"<svg aria-hidden=\"true\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-10 -10 120 120\"> <g fill=\"currentColor\"> <path d=\"M4.3,35.3v6.1h-4.4v9.7h4.4v2.6 c0,7.2,4.4,10.9,11.1,10.9c2.6,0,5.2-0.6,7.6-1.7v-7.7c-1.2,0.4-2.4,0.6-3.6,0.6c-2.2,0-4.1-1-4.1-3.9V35.3H4.3z M58.7,35.3V64h11 v-4c1.5,2.3,3.9,4.7,7.9,4.7c5.4,0,9.8-4.1,9.8-11.9c0-7.9-4.3-11.9-9.8-11.9c-4,0-6.4,2.4-7.9,4.7V35.3H58.7z M22.3,40.8 c-3.4,0-5.6,2.3-5.6,5.6c0,3.2,2.2,5.6,5.6,5.6s5.6-2.3,5.6-5.6S25.7,40.8,22.3,40.8L22.3,40.8z M29.4,41.4v14.7 c0,6.2,3.7,8.6,8.2,8.6s6.6-1.8,8.3-4.7v4h10.7V41.4h-11v13.8c0,2.2-1.2,3.1-2.7,3.1c-1.4,0-2.4-0.8-2.4-3.1V41.4H29.4z M89.1,41.4 V64h11V41.4H89.1z M72.9,47.1c2.2,0,3.5,2,3.5,5.6s-1.2,5.6-3.5,5.6s-3.5-2-3.5-5.6S70.6,47.1,72.9,47.1z\"/> </g> </svg>","drive":"<svg aria-hidden=\"true\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-10 -10 120 120\"> <g fill=\"currentColor\"> <path d=\"M32.9,6.4c11.3,0,21.2-0.1,31.1,0.1c1.2,0,2.9,1,3.5,2.1C77.9,26.5,88.2,44.4,98.9,63c-11.6,0-22.4,0.1-33.1-0.1 c-1.1,0-2.8-1.2-3.3-2.3C52.7,43,43.2,25.4,32.9,6.4z\"/> <path d=\"M100,67.3c-5.2,8.2-10.3,16.3-15.6,24.4c-0.7,1-2.5,1.8-3.7,1.8c-20.8,0.1-41.7,0.1-64.1,0.1c5.8-9.9,10.7-18.5,15.9-27 c0.5-0.9,2.5-1.4,3.9-1.3c20.6,0.3,41.2,0.6,61.8,1C98.6,66.2,98.9,66.7,100,67.3z\"/> <path d=\"M30.8,7.5c5.3,9.9,10.1,18.6,14.5,27.4c0.6,1.2,0.5,3.4-0.2,4.6C35,56.8,24.5,74.1,14.2,91.4c-0.2,0.3-0.7,0.4-1.4,0.8 C8.7,83.6,4.5,75.1,0.6,66.4c-0.7-1.5-0.8-3.8,0-5.2C10.3,43.6,20.3,26.1,30.8,7.5z\"/> </g> </svg>","x":"<svg aria-hidden=\"true\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-10 -10 120 120\"> <g fill=\"currentColor\"> <path d=\"M78.8,4.8h15.3L60.6,43.1L100,95.2H69.1L45,63.6L17.3,95.2H2l35.8-41L0,4.8h31.6l21.8,28.9L78.8,4.8z M73.4,86 h8.5L27,13.5h-9.1L73.4,86L73.4,86z\"/> </g> </svg>","web":"<svg aria-hidden=\"true\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-10 -10 120 120\"> <g fill=\"currentColor\"> <path d=\"M38,93c-2.5-0.6-5-1.5-7.4-2.6c-0.3-0.1-0.6-0.3-0.9-0.4c-5.1-2.4-9.7-5.8-13.5-9.9l-4.9-6.3 c-1.1-1.7-2.1-3.5-2.9-5.4H0V31.6h8.4c0.8-1.8,1.8-3.6,2.9-5.4l3.3-4.6l1.6-1.7c3.8-4.1,8.4-7.5,13.5-9.9c0.3-0.1,0.6-0.3,0.9-0.4 C32.9,8.5,35.4,7.7,38,7c7.3-1.8,14-1.8,21.3,0c2.6,0.6,5.1,1.5,7.5,2.6c0.2,0.1,0.5,0.2,0.7,0.3c5.1,2.4,9.7,5.8,13.5,9.9l1.6,1.7 l3.3,4.6c1.1,1.7,2.1,3.5,2.9,5.4H100v36.9H88.9c-0.8,1.8-1.8,3.6-2.9,5.4l-3.3,4.6l-1.6,1.7c-3.8,4.1-8.4,7.5-13.5,9.9 c-0.2,0.1-0.5,0.2-0.7,0.3c-2.4,1.1-4.9,2-7.5,2.6C52,94.8,45.3,94.8,38,93L38,93z M80.7,76.8l3.2-4.5c1.1-1.5,1.9-3.2,2.7-4.9 l0.7-1.5h10.2V34.1H87.2l-0.7-1.5c-0.8-1.7-1.6-3.4-2.7-4.9l-3.2-4.5l-1.5-1.6c-3.5-3.9-7.9-7-12.7-9.3c-0.2-0.1-0.5-0.2-0.7-0.3 c-2.3-1-4.7-1.9-7.1-2.5c-6.9-1.7-13.3-1.7-20.2,0c-2.4,0.6-4.7,1.4-7,2.4c-0.3,0.1-0.5,0.2-0.8,0.4c-4.8,2.3-9.1,5.4-12.7,9.3 l-1.5,1.6l-3.2,4.5c-1.1,1.5-1.9,3.2-2.7,4.9l-0.7,1.5H2.5v31.8H10l0.7,1.5c0.7,1.6,1.5,3.4,2.6,4.9l4.9,6.3 c3.2,4.1,7.9,7,12.6,9.2c0.3,0.1,0.5,0.3,0.8,0.4c2.2,1,4.6,1.8,7,2.4c6.9,1.7,13.3,1.7,20.2,0c2.4-0.6,4.8-1.4,7.1-2.5 c0.2-0.1,0.5-0.2,0.7-0.3c4.8-2.3,9.1-5.4,12.7-9.3L80.7,76.8z\"/> <path d=\"M44.6,57.6l-4.4-14.3h2.5l2.3,8.2l0.8,3.1c0-0.2,0.3-1.1,0.7-2.9l2.3-8.3h2.5l2.1,8.3l0.7,2.7l0.8-2.8l2.4-8.2 h2.3l-4.5,14.3h-2.5l-2-8.7L50,46.6l-2.9,11H44.6L44.6,57.6z M6.3,63.3h88.6V36.7H5.1v26.7h1.2V63.3z M23.9,43.3l2.1,8.3l0.7,2.7 l0.8-2.8l2.4-8.2h2.3l-4.5,14.3h-2.5L23.1,49l-0.6-2.4l-2.9,11h-2.5l-4.4-14.3h2.5l2.3,8.2l0.8,3.1c0-0.2,0.3-1.1,0.7-2.9l2.3-8.3 L23.9,43.3L23.9,43.3z M72.1,57.6l-4.4-14.3h2.5l2.3,8.2l0.8,3.1c0-0.2,0.3-1.1,0.7-2.9l2.3-8.3h2.5l2.1,8.3l0.7,2.7l0.8-2.8 l2.4-8.2h2.3l-4.5,14.3h-2.5l-2-8.7l-0.6-2.4l-2.9,11H72.1L72.1,57.6z\"/> <path d=\"M32.4,20.8c1.9-3.7,4.2-6.6,6.8-8.8c-2.3,0.6-4.4,1.3-6.5,2.3c-0.3,0.1-0.5,0.2-0.8,0.4 c-4.7,2.2-8.9,5.4-12.4,9.3c3.3,1.3,6.7,2.3,10.2,3.2C30.5,24.8,31.4,22.7,32.4,20.8L32.4,20.8z\"/> <path d=\"M65,27.6c-0.7-2-1.5-3.9-2.5-5.6c-3.6-6.9-8.6-11.2-13.9-11.2c-5.4,0-10.3,4.3-13.9,11.2 c-0.9,1.7-1.7,3.6-2.5,5.6c0.2,0,0.4,0.1,0.6,0.1c5.1,1,10.3,1.5,15.7,1.5s10.6-0.5,15.7-1.5C64.6,27.7,64.8,27.6,65,27.6L65,27.6z \"/> <path d=\"M77.8,23.9c-3.5-3.9-7.7-7-12.4-9.3c-0.2-0.1-0.4-0.2-0.7-0.3c-2.1-1-4.3-1.7-6.6-2.3c2.5,2.1,4.8,5.1,6.8,8.8 c1,1.9,1.9,4,2.7,6.3C71.1,26.2,74.5,25.1,77.8,23.9L77.8,23.9z\"/> <path d=\"M85,35.4c-1.4-3.4-3.2-6.6-5.4-9.5c-3.6,1.4-7.4,2.6-11.2,3.5c0.6,1.9,1.1,3.9,1.5,5.9L85,35.4L85,35.4z\"/> <path d=\"M67.2,35.4c-0.4-1.9-0.8-3.6-1.4-5.4c-0.3,0.1-0.6,0.1-1,0.2c-5.3,1-10.7,1.6-16.2,1.6s-11-0.5-16.2-1.6 c-0.3-0.1-0.6-0.1-1-0.2c-0.5,1.7-1,3.5-1.4,5.4H67.2L67.2,35.4z\"/> <path d=\"M27.4,35.4c0.4-2.1,0.9-4,1.5-5.9c-3.8-0.9-7.6-2.1-11.2-3.5c-2.2,2.9-4.1,6-5.4,9.5L27.4,35.4L27.4,35.4z\"/> <path d=\"M28.9,70.5c-0.6-1.9-1.1-3.9-1.5-5.9H12.3c1.4,3.4,3.2,6.6,5.4,9.5C21.4,72.6,25.1,71.4,28.9,70.5L28.9,70.5z\" /> <path d=\"M65.8,69.9c0.5-1.7,1-3.5,1.4-5.4H30.1c0.4,1.9,0.8,3.6,1.4,5.4c0.3-0.1,0.6-0.1,1-0.2 c5.3-1,10.7-1.6,16.2-1.6s11,0.5,16.2,1.6C65.2,69.8,65.5,69.8,65.8,69.9L65.8,69.9z\"/> <path d=\"M79.6,74c2.2-2.9,4.1-6,5.4-9.5H69.9c-0.4,2.1-0.9,4-1.5,5.9C72.2,71.4,75.9,72.6,79.6,74L79.6,74z\"/> <path d=\"M62.6,78c0.9-1.7,1.7-3.6,2.5-5.6c-0.2,0-0.4-0.1-0.6-0.1c-5.1-1-10.3-1.5-15.7-1.5S38,71.3,32.9,72.3 c-0.2,0-0.4,0.1-0.6,0.1c0.7,2,1.5,3.9,2.5,5.6c3.6,6.9,8.6,11.2,13.9,11.2S58.9,84.9,62.6,78L62.6,78z\"/> <path d=\"M39.2,88c-2.5-2.1-4.8-5.1-6.8-8.8c-1-1.9-1.9-4-2.7-6.3c-3.5,0.8-6.9,1.9-10.2,3.2c3.5,3.9,7.7,7,12.4,9.3 c0.3,0.1,0.5,0.2,0.8,0.4C34.7,86.7,36.9,87.5,39.2,88L39.2,88z\"/> <path d=\"M65.4,85.4c4.7-2.2,8.9-5.4,12.4-9.3c-3.3-1.3-6.7-2.3-10.2-3.2c-0.8,2.3-1.7,4.3-2.7,6.3 c-1.9,3.7-4.2,6.6-6.8,8.8c2.3-0.6,4.5-1.3,6.6-2.3C65,85.6,65.2,85.5,65.4,85.4L65.4,85.4z\"/> </g> </svg>","rave-dj":"<svg aria-hidden=\"true\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-10 -10 120 120\"> <g fill=\"currentColor\"> <path d=\"M7.7,100h25.6c16.2,0,24.3-8.6,24.3-24.8V24.8C57.5,8.9,49.5,0,33.3,0H7.7V100z M33,14.3 c5.1,0,8.4,2.7,8.4,9.7v52c0,7.3-3.2,9.7-8.4,9.7h-9.2V14.3H33z\"/> <path d=\"M61.6,99.7c2.7,0.3,5.1,0.3,7.8,0.3c12.1,0,22.9-5.1,22.9-25.1V0H76.1v76c0,7.8-4,9.4-9.2,9.4 c-1.6,0-3.8,0-5.7-0.3v14.6H61.6z\"/> </g> </svg>"};
  function providerBadgeHtml(provider, isLive) {
    if (isLive) return '<span class="card-provider live">LIVE</span>';
    const p = String(provider || '').toLowerCase();
    const map = [
      ['youtube', 'youtube', 'YouTube'],
      ['vkvideo', 'vk', 'VK Видео'],
      ['vk.', 'vk', 'VK Видео'],
      ['rutube', 'rutube', 'Rutube'],
      ['vimeo', 'vimeo', 'Vimeo'],
      ['twitch', 'twitch', 'Twitch'],
      ['soundcloud', 'soundcloud', 'SoundCloud'],
      ['netflix', 'netflix', 'Netflix'],
      ['prime', 'prime', 'Prime Video'],
      ['amazon', 'prime', 'Prime Video'],
      ['crunchyroll', 'crunchyroll', 'Crunchyroll'],
      ['tubi', 'tubi', 'Tubi'],
      ['drive', 'drive', 'Google Drive'],
      ['rave-dj', 'rave-dj', 'Rave DJ'],
      ['ravedj', 'rave-dj', 'Rave DJ'],
      ['hbo', 'hbo', 'HBO'],
      ['max', 'max', 'Max'],
      ['twitter', 'x', 'X'],
      ['web', 'web', 'Web'],
    ];
    if (p === 'vk') return `<span class="card-provider icon-only" title="VK Видео">${BADGE_SVGS.vk}</span>`;
    if (p === 'x') return `<span class="card-provider icon-only" title="X">${BADGE_SVGS.x}</span>`;
    for (const [needle, key, title] of map) {
      if (p.includes(needle) && BADGE_SVGS[key]) {
        return `<span class="card-provider icon-only" title="${title}">${BADGE_SVGS[key]}</span>`;
      }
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
    state.serverLikes = [];
    state.recents = [];
    state.lastReadSent = {};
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
      const bk = $('login-bokeh');
      if (bk && !bk.getAttribute('src') && bk.dataset.src) {
        bk.setAttribute('src', bk.dataset.src);
        bk.play().catch(() => {});
      }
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
    const bk = $('login-bokeh');
    if (bk && bk.getAttribute('src')) {
      try { bk.pause(); } catch {}
      bk.removeAttribute('src');
      try { bk.load(); } catch {}
    }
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
      if (!isHost(u.hostname, 'vk.com') && !isHost(u.hostname, 'vkvideo.ru') && !isHost(u.hostname, 'vk.ru')) return null;
      if (u.pathname.includes('video_ext.php')) return safe;
      const m = safe.match(/video(-?\d+)_(\d+)/i);
      if (m) return `https://vkvideo.ru/video_ext.php?oid=${m[1]}&id=${m[2]}&hd=2`;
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

  function countryCodeToFlag(code) {
    const c = String(code || '').trim().toUpperCase();
    if (!/^[A-Z]{2}$/.test(c)) return '';
    return String.fromCodePoint(0x1F1E6 + c.charCodeAt(0) - 65, 0x1F1E6 + c.charCodeAt(1) - 65);
  }
  function pvFormatWatchMin(min) {
    const m = Number(min);
    if (!Number.isFinite(m) || m < 0) return '—';
    if (m < 60) return `${Math.round(m)} мин`;
    const h = Math.round(m / 60);
    return `${h} ч`;
  }
  function pvFormatLastSeen(ts, isOnline) {
    if (isOnline === true) return { text: 'В сети', online: true };
    const t = Number(ts);
    if (!Number.isFinite(t) || t <= 0) return null;
    const diffMin = Math.max(0, Math.floor((Date.now() - t) / 60000));
    if (diffMin < 2) return { text: 'В сети', online: true };
    if (diffMin < 60) return { text: `${diffMin} мин назад`, online: false };
    const diffH = Math.floor(diffMin / 60);
    if (diffH < 24) return { text: `${diffH} ч назад`, online: false };
    const diffD = Math.floor(diffH / 24);
    if (diffD < 30) return { text: `${diffD} дн назад`, online: false };
    return { text: new Date(t).toLocaleDateString('ru-RU'), online: false };
  }
  function pvGenreLabel(key) {
    const map = {
      animation: 'Анимация', comedy: 'Комедия', action: 'Боевик', family: 'Семейный',
      fantasy: 'Фэнтези', drama: 'Драма', horror: 'Ужасы', thriller: 'Триллер',
      crime: 'Криминал', romance: 'Мелодрама', music: 'Музыка', gaming: 'Игры',
      scifi: 'Фантастика', sci_fi: 'Фантастика', documentary: 'Документальное',
      adventure: 'Приключения', mystery: 'Детектив', history: 'История', sport: 'Спорт',
    };
    const clean = String(key || '').replace(/^genre_/i, '').toLowerCase();
    return map[clean] || (clean ? clean.charAt(0).toUpperCase() + clean.slice(1) : '');
  }
  function pvNormalizeVideos(arr) {
    return (Array.isArray(arr) ? arr : []).map((v) => {
      const inner = v?.video || v || {};
      const url = safeHttpUrl(inner.url || inner.videoUrl || '');
      const title = inner.title || inner.videoTitle || '';
      const thumb = safeHttpUrl(inner.thumbnail || inner.videoThumbnail || inner.thumbnails?.high || inner.thumbnails?.medium || '');
      const prov = inner.videoProvider || inner.provider || 'web';
      if (!url && !title) return null;
      return { url, title: title || url, thumb, prov };
    }).filter(Boolean).slice(0, 8);
  }
  function pvRenderVideosTab(tabKey) {
    const list = state.pvVideosByTab?.[tabKey] || [];
    const box = $('upm-videos');
    if (!box) return;
    $('upm-video-tabs')?.querySelectorAll('.pv-tab').forEach((b) => {
      b.classList.toggle('active', b.dataset.pvTab === tabKey);
    });
    box.innerHTML = list.map((v) => `<button type="button" class="pv-video-row" data-pv-url="${esc(v.url || '')}" data-pv-prov="${esc(v.prov)}">
      ${v.thumb ? `<img class="pv-video-thumb" src="${esc(v.thumb)}" alt="" loading="lazy" />` : ''}
      <div class="pv-video-meta">
        <span class="pv-video-title">${esc(v.title)}</span>
        <span class="pv-video-sub">${esc(v.prov)}</span>
      </div>
    </button>`).join('');
  }
  function openUserProfile(uid, fallbackName, fallbackAvatar) {
    if (!uid) return;
    state.viewingProfileUid = Number(uid);
    state.pvVideosByTab = {};
    setSingleAvatar($('upm-avatar'), fallbackName || 'R', fallbackAvatar || '');
    const banner = $('upm-banner');
    if (banner) {
      const safeAv = safeHttpUrl(fallbackAvatar || '');
      banner.style.backgroundImage = safeAv ? `url("${safeAv.replace(/["\\]/g, '')}")` : '';
    }
    $('upm-name').textContent = fallbackName || `User ${uid}`;
    $('upm-handle').textContent = `ID ${uid}`;
    $('upm-flag')?.classList.add('hidden');
    $('upm-country')?.classList.add('hidden');
    $('upm-joined')?.classList.add('hidden');
    $('upm-status')?.classList.add('hidden');
    for (const id of ['upm-stat-friends', 'upm-stat-watch', 'upm-stat-session', 'upm-stat-hosted']) {
      if ($(id)) $(id).textContent = '—';
    }
    for (const id of [
      'upm-now-sec', 'upm-heatmap-sec', 'upm-providers-sec', 'upm-genres-sec', 'upm-channels-sec',
      'upm-keywords-sec', 'upm-friends-sec', 'upm-videos-sec', 'upm-gallery-sec', 'upm-links-sec',
    ]) $(id)?.classList.add('hidden');
    for (const id of [
      'upm-now-card', 'upm-heatmap', 'upm-providers', 'upm-genres', 'upm-channels',
      'upm-keywords', 'upm-friends', 'upm-video-tabs', 'upm-videos', 'upm-gallery', 'upm-links', 'upm-privacy-grid',
    ]) { if ($(id)) $(id).innerHTML = ''; }
    $('upm-bio-editor')?.classList.add('hidden');
    $('upm-bio').textContent = 'Загрузка…';
    const isSelf = Number(uid) === Number(state.auth?.session?.userId);
    $('btn-upm-edit-bio')?.classList.toggle('hidden', !isSelf);
    $('upm-privacy-sec')?.classList.toggle('hidden', !isSelf);
    const isFriend = state.friends.some((f) => Number(f.id) === Number(uid));
    const friendBtn = $('btn-upm-friend');
    if (friendBtn) {
      friendBtn.disabled = false;
      friendBtn.textContent = 'В друзья';
      friendBtn.classList.toggle('hidden', isSelf || isFriend);
    }
    $('btn-upm-dm').classList.toggle('hidden', isSelf);
    $('btn-upm-block').classList.toggle('hidden', isSelf);
    $('btn-upm-report')?.classList.toggle('hidden', isSelf);
    $('user-profile-modal').classList.remove('hidden');
    const cachedProf = profileCache.get(Number(uid));
    if (cachedProf && (Date.now() - cachedProf.at) < 60_000) {
      handleEvent({ type: 'profileData', ok: true, userId: Number(uid), profile: cachedProf.data });
    }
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

  function canonicalResumeKey(raw) {
    const safe = safeHttpUrl(raw);
    if (!safe) return '';
    const yt = parseYouTubeId(safe);
    if (yt) return 'yt:' + yt;
    const vk = safe.match(/video(-?\d+_\d+)/i);
    if (vk) return 'vk:' + vk[1];
    const rt = parseRutubeId(safe);
    if (rt) return 'rt:' + rt;
    try {
      const u = new URL(safe);
      return (u.hostname.replace(/^www\./, '') + u.pathname).toLowerCase().replace(/\/+$/, '');
    } catch { return safe.toLowerCase(); }
  }
  function loadResumeMap() {
    try {
      const parsed = JSON.parse(localStorage.getItem('rave_resume_map') || '{}');
      if (parsed && typeof parsed === 'object') state.resumeMap = parsed;
    } catch { state.resumeMap = {}; }
  }
  loadResumeMap();
  function getSavedResume(url) {
    const k = canonicalResumeKey(url);
    return (k && state.resumeMap[k]) ? state.resumeMap[k] : null;
  }
  function saveResumePos(url, posMs, durMs) {
    const k = canonicalResumeKey(url);
    const posS = Math.floor((posMs || 0) / 1000);
    const durS = Math.floor((durMs || 0) / 1000);
    if (!k || posS < 5) return;
    const now = Date.now();
    if (now - state.lastResumeSaveAt < 5000) return;
    state.lastResumeSaveAt = now;
    state.resumeMap[k] = { posS, durS: durS > 0 ? durS : 0, ts: now };
    const keys = Object.keys(state.resumeMap);
    if (keys.length > 200) {
      keys.sort((a, b) => (state.resumeMap[a].ts || 0) - (state.resumeMap[b].ts || 0));
      for (const old of keys.slice(0, keys.length - 200)) delete state.resumeMap[old];
    }
    try { localStorage.setItem('rave_resume_map', JSON.stringify(state.resumeMap)); } catch {}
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
      const ytFallback = parseYouTubeId(h.url);
      const safeThumb = safeHttpUrl(h.thumbnail) || (ytFallback ? `https://i.ytimg.com/vi/${encodeURIComponent(ytFallback)}/hqdefault.jpg` : null);
      const thumbHtml = safeThumb
        ? `<img class="card-thumb" src="${esc(safeThumb)}" alt="" loading="lazy" decoding="async" />`
        : `<div class="card-thumb-fallback">${PLAY_SVG_SM}</div>`;
      const saved = getSavedResume(h.url);
      const resumeS = Math.max(Number(h.resume_s || 0), Number(saved?.posS || 0));
      const durS = Math.max(Number(h.duration_s || 0), Number(saved?.durS || 0));
      const ratio = durS > 0 ? Math.max(0, Math.min(1, resumeS / durS)) : (resumeS > 0 ? 0.12 : 0);
      const timePill = durS > 0
        ? `<span class="card-thumb-time">${resumeS >= 5 ? `${fmtTime(resumeS)} / ${fmtTime(durS)}` : fmtTime(durS)}</span>`
        : (resumeS >= 5 ? `<span class="card-thumb-time">${fmtTime(resumeS)}</span>` : '');
      const sub = [h.author, h.provider ? h.provider.toUpperCase() : ''].filter(Boolean).join(' · ') || 'Недавнее видео';
      const resumeLine = resumeS >= 5
        ? `<div class="history-resume-pill">▶ Остановились на ${fmtTime(resumeS)}${durS > 0 ? ` / ${fmtTime(durS)}` : ''}</div>`
        : `<div class="card-meta-line">Нажмите, чтобы продолжить в комнате</div>`;
      return `<div class="room-card history-card" role="button" tabindex="0" data-history-url="${esc(h.url)}" data-history-provider="${esc(h.provider || '')}" data-history-resume="${Math.floor(resumeS)}">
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
          ${resumeLine}
          <div class="card-progress-wrap${ratio < 0.01 ? ' empty' : ''}">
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

  function renderContinueWatching() {
    const wrap = $('continue-watching-wrap');
    if (!wrap) return;
    if (state.activeChip !== 'all' || state.filter.trim() || !state.auth?.signedIn) {
      wrap.classList.add('hidden');
      wrap.innerHTML = '';
      return;
    }
    const items = (state.historyItems || []).map((h) => {
      const saved = getSavedResume(h.url);
      const resumeS = Math.max(Number(h.resume_s || 0), Number(saved?.posS || 0));
      const durS = Math.max(Number(h.duration_s || 0), Number(saved?.durS || 0));
      return { ...h, resumeS, durS };
    }).filter((h) => h.url && h.resumeS >= 5).slice(0, 4);
    if (items.length === 0) {
      wrap.classList.add('hidden');
      wrap.innerHTML = '';
      return;
    }
    wrap.innerHTML = `<div class="continue-head"><span>Продолжить просмотр</span></div>
      <div class="continue-grid">${items.map((h) => {
        const yt = parseYouTubeId(h.url);
        const thumb = safeHttpUrl(h.thumbnail) || (yt ? `https://i.ytimg.com/vi/${encodeURIComponent(yt)}/hqdefault.jpg` : null);
        const ratio = h.durS > 0 ? Math.max(0, Math.min(1, h.resumeS / h.durS)) : 0.15;
        return `<button type="button" class="continue-card" data-cw-url="${esc(h.url)}" data-cw-provider="${esc(h.provider || 'web')}" data-cw-resume="${Math.floor(h.resumeS)}">
          ${thumb ? `<img class="continue-thumb" src="${esc(thumb)}" alt="" loading="lazy" />` : `<span class="continue-thumb-fallback">${PLAY_SVG_SM}</span>`}
          <span class="continue-meta">
            <span class="continue-title">${esc(h.title)}</span>
            <span class="continue-sub">▶ ${fmtTime(h.resumeS)}${h.durS > 0 ? ` / ${fmtTime(h.durS)}` : ''}</span>
            <span class="continue-bar"><span class="continue-bar-fill" style="display:block;width:${(ratio * 100).toFixed(1)}%"></span></span>
          </span>
        </button>`;
      }).join('')}</div>`;
    wrap.classList.remove('hidden');
  }

  function renderLobby() {
    renderContinueWatching();
    if (state.activeChip === 'fav') {
      send({ cmd: 'list_likes' });
    }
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
    const txt = arr.length === 1
      ? `${arr[0]} печатает`
      : arr.length === 2
        ? `${arr[0]} и ${arr[1]} печатают`
        : `${arr[0]} и ещё ${arr.length - 1} печатают`;
    el.innerHTML = `<img class="typing-anim-ico" src="assets/typing.webp" alt="" /><span>${esc(txt)}</span>`;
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
    } else if (src.includes('vk.com/video_ext.php') || src.includes('vkvideo.ru/video_ext.php') || src.includes('vk.ru/video_ext.php')) {
      if (stateChanged) {
        state.lastYtState = stateKey;
        try { cw.postMessage(JSON.stringify({ js_api: 1, method: play ? 'play' : 'pause' }), '*'); } catch {}
      }
      if (seekNeeded) {
        try { cw.postMessage(JSON.stringify({ js_api: 1, method: 'seek', time: sec }), '*'); } catch {}
      }
    } else if (src.includes('rutube.ru/play/embed/')) {
      if (stateChanged) {
        state.lastYtState = stateKey;
        try { cw.postMessage(JSON.stringify({ type: play ? 'player:play' : 'player:pause', data: {} }), 'https://rutube.ru'); } catch {}
      }
      if (seekNeeded) {
        try { cw.postMessage(JSON.stringify({ type: 'player:setCurrentTime', data: { time: sec } }), 'https://rutube.ru'); } catch {}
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
    if (state.room?.active && state.room?.videoUrl && posMs >= 5000) {
      saveResumePos(state.room.videoUrl, posMs, durMs);
    }
  }

  function setHomeTab(tab) {
    if ($('browse-bar') && !$('browse-bar').classList.contains('hidden')) {
      send({ cmd: 'close_provider_picker' });
    }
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
      if (state.recents.length === 0) send({ cmd: 'list_recents' });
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
          <button type="button" class="friend-av-btn" data-profile-uid="${esc(f.id)}" data-profile-name="${esc(f.name)}" data-profile-av="${esc(f.avatar || '')}" title="Открыть профиль">
            <div class="friend-av-wrap">
              ${avatarHtml(f.name, f.avatar, 'avatar-md', false)}
            </div>
          </button>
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
          <button type="button" class="friend-av-btn" data-profile-uid="${esc(f.id)}" data-profile-name="${esc(f.name)}" data-profile-av="${esc(f.avatar || '')}" title="Открыть профиль">
            <div class="friend-av-wrap">
              ${avatarHtml(f.name, f.avatar, 'avatar-md', false)}
            </div>
          </button>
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
    if ($('browse-bar') && !$('browse-bar').classList.contains('hidden')) {
      send({ cmd: 'close_provider_picker' });
    }
    const isNewMesh = r.meshId !== state.lastMeshId;
    state.lastMeshId = r.meshId || '';

    setAmbient(r.videoThumbnail || '', false);
    const titleStr = r.videoTitle || `Комната ${(r.meshId || '').slice(0, 8)}`;
    $('room-nav-title').textContent = titleStr;
    const pill = $('room-nav-pill');
    pill.textContent = r.status || '—';
    pill.className = `status-pill ${r.statusKind || 'connecting'}`;
    const provLabel = String(r.videoProvider || 'RAVE').toUpperCase();
    if ($('room-media-provider')) $('room-media-provider').textContent = provLabel;
    const thUrl = safeHttpUrl(r.videoThumbnail || '');
    const rmhTh = $('room-media-thumb');
    if (rmhTh) rmhTh.style.backgroundImage = thUrl ? `url("${thUrl.replace(/["\\]/g, '')}")` : '';
    const rwTh = $('rw-now-thumb');
    if (rwTh) rwTh.style.backgroundImage = thUrl ? `url("${thUrl.replace(/["\\]/g, '')}")` : '';
    if ($('rw-now-title')) $('rw-now-title').textContent = titleStr;
    if ($('rw-invite-link')) $('rw-invite-link').textContent = r.meshId ? `rave://mesh/${r.meshId}` : '—';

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
      $('player-overlay')?.classList.toggle('is-embed', !isDirect && Boolean(stage.querySelector('iframe')));
    }

    if (state.pendingResumeSeek && r.statusKind === 'connected' && r.role === 'host') {
      const pr = state.pendingResumeSeek;
      const curKey = canonicalResumeKey(r.videoUrl || '');
      if (Date.now() - pr.setAt > 30_000) {
        state.pendingResumeSeek = null;
      } else if (!curKey || curKey === pr.key) {
        state.pendingResumeSeek = null;
        send({ cmd: 'set_playback', posMs: pr.posMs, play: true });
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

    // Members (fill self avatar/name from active session when backend sends placeholder)
    const mySess = state.auth?.session;
    const myUid = mySess?.userId;
    const rawMembers = r.members || [];
    const members = rawMembers.map((u) => {
      const isMe = (myUid != null && Number(u.id) === Number(myUid)) || (rawMembers.length === 1 && u.host && mySess);
      if (!isMe) return u;
      const nm = (!u.name || /^User\s+\d+$/i.test(u.name) || u.name === 'You') ? (mySess?.name || u.name) : u.name;
      return { ...u, name: nm, avatar: u.avatar || mySess?.avatar || '' };
    });
    const leaderIds = new Set(members.filter((u) => u.host).map((u) => u.id));
    const membersKey = `${isHost ? 1 : 0}|` + members.map((u) => `${u.id}:${u.host ? 1 : 0}:${u.name}:${u.avatar || ''}`).join('|');
    if (membersKey !== state.lastMembersKey) {
      state.lastMembersKey = membersKey;
      $('room-avatar-stack').innerHTML = members.slice(0, 4)
        .map((u) => avatarHtml(u.name, u.avatar, 'avatar-md', u.host)).join('');
      $('room-member-count').textContent = `${members.length} в комнате`;
      const navBadge = $('room-nav-member-badge');
      if (navBadge) navBadge.textContent = String(members.length);
      $('btn-members-toggle')?.classList.toggle('show-many', members.length > 1);
      $('room-members-panel').innerHTML = members.map((u) => {
        const isSelf = Number(u.id) === Number(myUid);
        const canMod = isHost && !isSelf;
        const actions = [];
        if (u.host && !canMod) actions.push('<span class="member-role">Лидер</span>');
        if (canMod) {
          actions.push(`<button type="button" class="friend-icon-btn" data-promote-uid="${esc(u.id)}" title="Передать лидерство" aria-label="Передать лидерство">${ICO_CROWN_SM}</button>`);
          actions.push(`<button type="button" class="friend-icon-btn" data-mute-uid="${esc(u.id)}" title="Заглушить микрофон" aria-label="Заглушить микрофон">${ICO_MUTE}</button>`);
          actions.push(`<button type="button" class="friend-icon-btn danger" data-kick-uid="${esc(u.id)}" title="Исключить" aria-label="Исключить из комнаты">${ICO_CLOSE}</button>`);
        }
        if (!isSelf) {
          const lm = state.localMutedUids.has(Number(u.id));
          actions.push(`<button type="button" class="friend-icon-btn${lm ? ' muted-local' : ''}" data-local-mute-uid="${esc(u.id)}" title="${lm ? 'Включить голос участника (для себя)' : 'Заглушить участника (для себя)'}" aria-label="Локальный мут">${ICO_MUTE}</button>`);
          actions.push(`<button type="button" class="friend-icon-btn danger" data-block-uid="${esc(u.id)}" data-confirm="0" title="Заблокировать" aria-label="Заблокировать пользователя">${ICO_BAN}</button>`);
        }
        return `
        <div class="member-row${Number(state.activeSpeakerUid) === Number(u.id) ? ' speaking' : ''}" data-member-uid="${esc(u.id)}">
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
          ? `<div class="chat-reply-quote" data-reply-target="${esc(c.replyToId || c.replyId || '')}" data-reply-snippet="${esc(c.replyText)}" title="Перейти к сообщению">${esc(c.replyText)}</div>`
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
          <div class="chat-avatar-lane">${grouped ? '' : `<button type="button" class="chat-prof-btn" data-profile-uid="${esc(c.from)}" data-profile-name="${esc(c.name)}" data-profile-av="${esc(c.avatar || '')}" title="Открыть профиль">${avatarHtml(c.name, c.avatar, 'avatar-md', leaderIds.has(c.from))}</button>`}</div>
          <div class="chat-msg-body">
            <div class="chat-msg-head">
              <button type="button" class="chat-prof-btn" data-profile-uid="${esc(c.from)}" data-profile-name="${esc(c.name)}" data-profile-av="${esc(c.avatar || '')}" title="Открыть профиль"><span class="chat-msg-name">${esc(c.name)}</span></button>
              <span class="chat-time">${fmtClockNow()}</span>
            </div>
            ${replyHtml}${textHtml}${mediaHtml}${grouped ? `<span class="chat-time chat-time-inline">${fmtClockNow()}</span>` : ''}
          </div>
        `;
        listEl.appendChild(div);
        appended += 1;
        if (!own && document.hidden && c.text) {
          sendNativeNotify(`${c.name || 'Комната'} · Rave-Rust`, String(c.text).slice(0, 120));
        }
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
        if (!state.historyAutoFetched) {
          state.historyAutoFetched = true;
          send({ cmd: 'list_history' });
        }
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
      if (state.activeChip === 'history' || state.activeChip === 'all') renderLobby();
    } else if (evt.type === 'blocked') {
      state.blockedUsers = evt.items || [];
      renderBlocked();
    } else if (evt.type === 'profileData') {
      if (Number(evt.userId) !== Number(state.viewingProfileUid)) return;
      if (!evt.ok) {
        $('upm-bio').textContent = evt.error || 'Не удалось загрузить профиль.';
        return;
      }
      const root = evt.profile || {};
      cacheProfileData(evt.userId, root);
      const prof = (root.profile && typeof root.profile === 'object') ? root.profile : root;
      const stats = (root.statistics && typeof root.statistics === 'object') ? root.statistics : (root.stats || {});
      const statVal = (x) => (x && typeof x === 'object' && 'value' in x) ? x.value : x;

      const name = prof.displayName || prof.name || root.displayName || root.name || $('upm-name').textContent;
      const rawHandle = prof.handle || root.handle || '';
      const handle = rawHandle ? `@${String(rawHandle).replace(/^@/, '')}` : `ID ${evt.userId}`;
      const av = prof.displayAvatar || prof.avatars?.large || prof.avatars?.medium || prof.avatars?.small || prof.avatar || root.displayAvatar || root.avatar || '';
      setSingleAvatar($('upm-avatar'), name, av);
      const banner = $('upm-banner');
      if (banner) {
        const bgUrl = safeHttpUrl(prof.banner || prof.cover || root.banner || av || '');
        banner.style.backgroundImage = bgUrl ? `url("${bgUrl.replace(/["\\]/g, '')}")` : '';
      }
      $('upm-name').textContent = name;
      $('upm-handle').textContent = handle;
      const cc = String(prof.country || prof.countryCode || root.country || '').trim().toUpperCase();
      const flag = countryCodeToFlag(cc);
      const flagEl = $('upm-flag');
      if (flagEl) {
        flagEl.textContent = flag;
        flagEl.classList.toggle('hidden', !flag);
      }
      const countryEl = $('upm-country');
      if (countryEl) {
        countryEl.textContent = cc;
        countryEl.classList.toggle('hidden', !cc);
      }
      const stInfo = pvFormatLastSeen(statVal(stats.lastOnline), statVal(stats.isOnline));
      const stEl = $('upm-status');
      if (stEl && stInfo) {
        stEl.textContent = stInfo.text;
        stEl.classList.toggle('is-online', stInfo.online);
        stEl.classList.remove('hidden');
      }
      const joinedEl = $('upm-joined');
      const created = statVal(stats.joinDate) || root.createdAt || root.joinedAt || root.created_at;
      if (joinedEl && created) {
        const dt = new Date(created);
        if (Number.isFinite(dt.getTime())) {
          joinedEl.textContent = `с ${dt.getFullYear()} г.`;
          joinedEl.classList.remove('hidden');
        }
      }
      const friendsN = statVal(stats.friends) ?? root.friendsCount ?? root.friendCount;
      const watchMin = statVal(stats.raveTime) ?? root.minutesWatched ?? root.watchMinutes;
      const maxSessMin = statVal(stats.longestSession);
      const maxHost = statVal(stats.largestHostedRave);
      if ($('upm-stat-friends')) $('upm-stat-friends').textContent = friendsN != null ? String(friendsN) : '—';
      if ($('upm-stat-watch')) $('upm-stat-watch').textContent = watchMin != null ? pvFormatWatchMin(watchMin) : '—';
      if ($('upm-stat-session')) $('upm-stat-session').textContent = maxSessMin != null ? pvFormatWatchMin(maxSessMin) : '—';
      if ($('upm-stat-hosted')) $('upm-stat-hosted').textContent = maxHost != null ? String(maxHost) : '—';

      // Bio (never render [object Object]!)
      const rawBio = root.bio;
      const bioStr = typeof rawBio === 'string'
        ? rawBio
        : (rawBio && typeof rawBio === 'object'
          ? (typeof rawBio.bio === 'string' ? rawBio.bio : (typeof rawBio.text === 'string' ? rawBio.text : (typeof rawBio.value === 'string' ? rawBio.value : (typeof rawBio.content === 'string' ? rawBio.content : ''))))
          : (typeof root.about === 'string' ? root.about : ''));
      $('upm-bio').textContent = bioStr.trim() || 'Нет описания профиля';
      if ($('upm-bio-input')) $('upm-bio-input').value = bioStr.trim();

      // Current active room ("Сейчас смотрит")
      const cms = Array.isArray(root.currentMeshes) ? root.currentMeshes : [];
      const liveMesh = cms[0]?.mesh;
      if (liveMesh?.id && $('upm-now-card') && $('upm-now-sec')) {
        const lt = liveMesh.videoTitle || liveMesh.title || 'Активная комната';
        const lth = safeHttpUrl(liveMesh.videoThumbnail || liveMesh.thumbnail || '');
        const lcnt = Array.isArray(cms[0]?.users) ? cms[0].users.length : 0;
        const lprov = String(liveMesh.videoProvider || '').toUpperCase();
        $('upm-now-card').innerHTML = `${lth ? `<img class="pv-now-thumb" src="${esc(lth)}" alt="" />` : ''}
          <div class="pv-now-meta">
            <div class="pv-now-title">${esc(lt)}</div>
            <div class="pv-now-sub">${esc(lprov)}${lcnt > 0 ? ` · ${lcnt} в комнате` : ''}</div>
          </div>
          <button type="button" class="pill-btn pill-primary" data-join-mesh="${esc(liveMesh.id)}">Войти</button>`;
        $('upm-now-sec').classList.remove('hidden');
      }

      // Privacy section controls (self only)
      const isSelfProf = Number(evt.userId) === Number(state.auth?.session?.userId);
      if (isSelfProf && $('upm-privacy-grid') && $('upm-privacy-sec')) {
        const PRIV_SECS = [
          ['bio', 'О себе'],
          ['statistics', 'Статистика'],
          ['friends', 'Друзья'],
          ['activity', 'Видео / История'],
          ['topChannels', 'Топ-каналы'],
          ['categoriesAndProviders', 'Платформы и жанры'],
          ['keywords', 'Интересы'],
          ['gallery', 'Галерея'],
          ['connections', 'Ссылки'],
        ];
        $('upm-privacy-grid').innerHTML = PRIV_SECS.map(([sec, lbl]) => {
          const cur = root[sec]?.metadata?.privacy || 'public';
          return `<label class="pv-priv-row"><span>${esc(lbl)}</span>
            <select class="pv-priv-select" data-priv-sec="${esc(sec)}">
              <option value="public"${cur === 'public' ? ' selected' : ''}>Все</option>
              <option value="friends"${cur === 'friends' ? ' selected' : ''}>Друзья</option>
              <option value="private"${cur === 'private' ? ' selected' : ''}>Только я</option>
            </select></label>`;
        }).join('');
        $('upm-privacy-sec').classList.remove('hidden');
      }

      // Activity heatmap (last 18*7 = 126 days)
      const days = Array.isArray(stats.raveTimeCharts?.days) ? stats.raveTimeCharts.days : [];
      if (days.length && $('upm-heatmap') && $('upm-heatmap-sec')) {
        const dayMap = new Map();
        for (const d of days) {
          const dt = new Date(Number(d?.date));
          if (!Number.isFinite(dt.getTime())) continue;
          const k = `${dt.getFullYear()}-${dt.getMonth()}-${dt.getDate()}`;
          dayMap.set(k, Number(d?.value) || 0);
        }
        const total = 18 * 7;
        const cells = [];
        const today = new Date();
        today.setHours(0, 0, 0, 0);
        for (let i = total - 1; i >= 0; i -= 1) {
          const dt = new Date(today.getTime() - i * 86400000);
          const k = `${dt.getFullYear()}-${dt.getMonth()}-${dt.getDate()}`;
          const val = dayMap.get(k) || 0;
          const lv = val <= 0 ? '' : val < 30 ? 'lv1' : val < 90 ? 'lv2' : val < 180 ? 'lv3' : 'lv4';
          cells.push(`<div class="pv-hm-cell ${lv}" title="${esc(dt.toLocaleDateString('ru-RU'))}: ${Math.round(val)} мин"></div>`);
        }
        $('upm-heatmap').innerHTML = cells.join('');
        $('upm-heatmap-sec').classList.remove('hidden');
      }

      // Providers bars (categoriesAndProviders.providers.slices)
      const ADULT_PROV = /^(PORNHUB|XVIDEOS|XHAMSTER|REDTUBE|XNXX|STRIPCHAT|CHATURBATE|SPANKBANG|YOUJIZZ)$/i;
      const provSlices = root.categoriesAndProviders?.providers?.slices;
      if (provSlices && typeof provSlices === 'object' && !Array.isArray(provSlices) && $('upm-providers') && $('upm-providers-sec')) {
        const entries = Object.entries(provSlices)
          .filter(([k, v]) => Number(v) > 0 && !ADULT_PROV.test(k))
          .sort((a, b) => Number(b[1]) - Number(a[1]))
          .slice(0, 6);
        const maxV = entries.length ? Number(entries[0][1]) : 1;
        if (entries.length) {
          $('upm-providers').innerHTML = entries.map(([k, v]) => {
            const pct = Math.max(4, Math.round((Number(v) / maxV) * 100));
            return `<div class="pv-bar-row">
              <span class="pv-bar-name">${esc(k === 'GOOGLEDRIVE' ? 'Google Drive' : k)}</span>
              <div class="pv-bar-track"><div class="pv-bar-fill" style="width:${pct}%"></div></div>
              <span class="pv-bar-val">${esc(pvFormatWatchMin(v))}</span>
            </div>`;
          }).join('');
          $('upm-providers-sec').classList.remove('hidden');
        }
      }

      // Genres chips (categoriesAndProviders.categories.slices)
      const catSlices = root.categoriesAndProviders?.categories?.slices;
      if (catSlices && typeof catSlices === 'object' && !Array.isArray(catSlices) && $('upm-genres') && $('upm-genres-sec')) {
        const entries = Object.entries(catSlices)
          .filter(([k, v]) => Number(v) > 0 && !/xxx|nsfw|adult/i.test(k))
          .sort((a, b) => Number(b[1]) - Number(a[1]))
          .slice(0, 10);
        if (entries.length) {
          $('upm-genres').innerHTML = entries.map(([k, v]) =>
            `<span class="pv-chip">${esc(pvGenreLabel(k))}<span class="pv-chip-muted">${esc(pvFormatWatchMin(v))}</span></span>`
          ).join('');
          $('upm-genres-sec').classList.remove('hidden');
        }
      }

      // Top channels (topChannels.channels)
      const rawCh = Array.isArray(root.topChannels?.channels) ? root.topChannels.channels : [];
      const chList = rawCh.filter((c) => c && c.title).slice(0, 6);
      if (chList.length && $('upm-channels') && $('upm-channels-sec')) {
        $('upm-channels').innerHTML = chList.map((c) => {
          const tUrl = safeHttpUrl(c.thumbnail || c.thumbnails?.['200'] || c.thumbnails?.['500'] || '');
          return `<div class="pv-channel-row">
            ${tUrl ? `<img class="pv-channel-av" src="${esc(tUrl)}" alt="" loading="lazy" />` : '<div class="pv-channel-av"></div>'}
            <div class="pv-channel-meta">
              <div class="pv-channel-title">${esc(c.title)}</div>
              <div class="pv-channel-sub">${esc((c.provider || '').toUpperCase())}${c.minutesWatched ? ` · ${esc(pvFormatWatchMin(c.minutesWatched))}` : ''}</div>
            </div>
          </div>`;
        }).join('');
        $('upm-channels-sec').classList.remove('hidden');
      }

      // Keywords / interests (keywords.clean.tagMinutes)
      const rawKw = Array.isArray(root.keywords?.clean?.tagMinutes)
        ? root.keywords.clean.tagMinutes
        : (Array.isArray(root.keywords) ? root.keywords : []);
      const kwClean = rawKw
        .map((k) => typeof k === 'string' ? { tag: k, minutes: 0 } : { tag: k?.tag || k?.name || k?.label || '', minutes: Number(k?.minutes) || 0 })
        .filter((k) => k.tag)
        .sort((a, b) => b.minutes - a.minutes)
        .slice(0, 14);
      if (kwClean.length && $('upm-keywords') && $('upm-keywords-sec')) {
        $('upm-keywords').innerHTML = kwClean.map((k) => `<span class="pv-chip">${esc(k.tag)}</span>`).join('');
        $('upm-keywords-sec').classList.remove('hidden');
      }

      // Close friends (friends.allTime.friends)
      const rawFr = Array.isArray(root.friends?.allTime?.friends)
        ? root.friends.allTime.friends
        : (Array.isArray(root.friends?.trending?.friends) ? root.friends.trending.friends : []);
      const frList = rawFr.filter((f) => f?.user?.id).slice(0, 8);
      if (frList.length && $('upm-friends') && $('upm-friends-sec')) {
        $('upm-friends').innerHTML = frList.map((f) => {
          const u = f.user;
          const fn = u.displayName || u.name || u.handle || `User ${u.id}`;
          const fav = u.displayAvatar || u.avatars?.large || u.avatar || '';
          const mins = Number(f.minutes || f.friendscore || 0);
          return `<button type="button" class="pv-friend-pill" data-profile-uid="${esc(u.id)}" data-profile-name="${esc(fn)}" data-profile-av="${esc(fav)}">
            ${avatarHtml(fn, fav, 'avatar-sm', false)}
            <span>${esc(fn)}</span>
            ${mins > 0 ? `<span class="pv-friend-time">${esc(pvFormatWatchMin(mins))}</span>` : ''}
          </button>`;
        }).join('');
        $('upm-friends-sec').classList.remove('hidden');
      }

      // Videos with tabs (activity.{history,topVideos,likes}.videos)
      const act = root.activity || {};
      const byTab = {
        history: pvNormalizeVideos(act.history?.videos),
        topVideos: pvNormalizeVideos(act.topVideos?.videos),
        likes: pvNormalizeVideos(act.likes?.videos),
      };
      state.pvVideosByTab = byTab;
      const tabDefs = [
        ['history', 'История'],
        ['topVideos', 'Топ'],
        ['likes', 'Лайки'],
      ].filter(([k]) => byTab[k].length > 0);
      if (tabDefs.length && $('upm-video-tabs') && $('upm-videos-sec')) {
        $('upm-video-tabs').innerHTML = tabDefs.map(([k, lbl]) =>
          `<button type="button" class="pv-tab" data-pv-tab="${k}">${lbl}</button>`
        ).join('');
        pvRenderVideosTab(tabDefs[0][0]);
        $('upm-videos-sec').classList.remove('hidden');
      }

      // Gallery photos (gallery.data)
      const rawGal = Array.isArray(root.gallery?.data) ? root.gallery.data : (Array.isArray(root.gallery) ? root.gallery : []);
      const galUrls = rawGal.map((g) => safeHttpUrl(typeof g === 'string' ? g : (g?.url || g?.image || g?.galleryItem || g?.large || g?.medium || ''))).filter(Boolean).slice(0, 12);
      if (galUrls.length && $('upm-gallery') && $('upm-gallery-sec')) {
        $('upm-gallery').innerHTML = galUrls.map((u) => `<img class="pv-gallery-img" src="${esc(u)}" alt="" loading="lazy" data-lightbox-url="${esc(u)}" />`).join('');
        $('upm-gallery-sec').classList.remove('hidden');
      }

      // Social links / connections (connections.sites)
      const rawLinks = Array.isArray(root.connections?.sites) ? root.connections.sites : (Array.isArray(root.connections) ? root.connections : []);
      const linksClean = rawLinks.map((l) => {
        if (typeof l === 'string') { const u = safeHttpUrl(l); return u ? { label: u.replace(/^https?:\/\/(www\.)?/, '').split('/')[0], url: u } : null; }
        const u = safeHttpUrl(l?.url || l?.href || l?.link || '');
        if (!u) return null;
        return { label: l?.title || l?.site || l?.name || u.replace(/^https?:\/\/(www\.)?/, '').split('/')[0], url: u };
      }).filter(Boolean).slice(0, 8);
      if (linksClean.length && $('upm-links') && $('upm-links-sec')) {
        $('upm-links').innerHTML = linksClean.map((l) => `<button type="button" class="pv-link-btn" data-ext-url="${esc(l.url)}">${esc(l.label)}</button>`).join('');
        $('upm-links-sec').classList.remove('hidden');
      }
    } else if (evt.type === 'unblocked') {
      if (evt.ok) {
        state.blockedUsers = state.blockedUsers.filter((u) => Number(u.id) !== Number(evt.userId));
        renderBlocked();
      }
    } else if (evt.type === 'friends') {
      const prevReqCount = state.friendRequestsLoaded ? (state.friendRequests || []).length : -1;
      state.friendsLoading = false;
      state.friends = evt.items || [];
      state.friendRequests = evt.requests || [];
      state.friendRequestsLoaded = true;
      state.friendsError = evt.error || null;
      if (prevReqCount >= 0 && state.friendRequests.length > prevReqCount) {
        const latest = state.friendRequests[0];
        sendNativeNotify('Новая заявка в друзья', latest?.name ? `${latest.name} хочет добавить вас в друзья` : 'Откройте раздел «Друзья»');
      }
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
      $('btn-create-room-submit').textContent = state.createProvider === 'web' ? 'Создать по URL' : 'Создать';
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
      state.dmInFlight = false;
      const errTxt = String(evt.error || '');
      if (/429|slow down|too many/i.test(errTxt)) {
        state.dmBackoffUntil = Date.now() + 90_000;
        return;
      }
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
        sendNativeNotify('Rave-Rust', 'Новое личное сообщение');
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
      state.dmMsgInFlight = false;
      if (evt.threadId !== state.activeDmThreadId) return;
      if (/429|slow down|too many/i.test(String(evt.error || ''))) {
        state.dmBackoffUntil = Date.now() + 90_000;
        return;
      }
      const incoming = evt.messages || [];
      const sig = incoming.map((m) => `${m.id}:${m.ts_ms || 0}:${m.text.length}:${m.media_url || ''}`).join('|');
      if (sig === state.lastDmSig) return;
      const prevLen = state.dmMessages.length;
      state.lastDmSig = sig;
      state.dmMessages = incoming;
      if (prevLen > 0 && incoming.length > prevLen && Number(incoming[incoming.length - 1].from) !== Number(state.auth?.session?.userId)) {
        playChime();
      }
      const lastM = incoming[incoming.length - 1];
      const myUidR = Number(state.auth?.session?.userId);
      if (lastM && lastM.id && Number(lastM.from) !== myUidR && state.lastReadSent[evt.threadId] !== lastM.id) {
        state.lastReadSent[evt.threadId] = lastM.id;
        send({ cmd: 'dm_read_receipt', threadId: evt.threadId, messageId: String(lastM.id) });
      }
      renderDmChat();
    } else if (evt.type === 'dmDeleted') {
      if (evt.ok && evt.threadId === state.activeDmThreadId) {
        state.dmMessages = state.dmMessages.filter((m) => String(m.id) !== String(evt.messageId));
        state.lastDmSig = state.dmMessages.map((m) => `${m.id}:${m.ts_ms || 0}:${m.text.length}:${m.media_url || ''}`).join('|');
        renderDmChat();
      } else if (evt.error) {
        showToast(evt.error, 'err');
      }
    } else if (evt.type === 'likes') {
      state.serverLikes = evt.items || [];
      if (state.activeChip === 'fav') renderLobby();
    } else if (evt.type === 'likeDeleted') {
      if (evt.ok) {
        state.serverLikes = state.serverLikes.filter((x) => String(x.id) !== String(evt.likeId));
        if (state.activeChip === 'fav') renderLobby();
      } else if (evt.error) {
        showToast(evt.error, 'err');
      }
    } else if (evt.type === 'pickerOpened') {
      $('browse-bar')?.classList.remove('hidden');
      const inp = $('browse-url-input');
      if (inp && evt.url) inp.value = evt.url;
      renderBrowseHistory();
      updateBrowseCreateBadge(evt.url || '');
    } else if (evt.type === 'pickerUrl') {
      const inp = $('browse-url-input');
      if (inp && document.activeElement !== inp && evt.url) inp.value = evt.url;
      if (evt.url) saveBrowseHistory(evt.url);
      updateBrowseCreateBadge(evt.url || '');
    } else if (evt.type === 'pickerClosed') {
      $('browse-bar')?.classList.add('hidden');
      updateBrowseCreateBadge('');
    } else if (evt.type === 'chatImageReady') {
      if (!evt.ok) { showToast(evt.error || 'Не удалось загрузить фото', 'err'); return; }
      if (state.room?.active && (!evt.meshId || evt.meshId === state.room.mesh_id)) {
        send({ cmd: 'deliver_chat_image', meshId: evt.meshId || state.room.meshId || '', url: evt.url, text: evt.text || '', replyId: evt.replyId || null });
      }
    } else if (evt.type === 'recents') {
      state.recents = evt.items || [];
      renderRecents();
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
    } else if (evt.type === 'roomQueue') {
      const items = (evt.data && (evt.data.items || evt.data.queue || (Array.isArray(evt.data) ? evt.data : []))) || [];
      state.roomQueue = Array.isArray(items) ? items : [];
      renderRoomQueueList();
    } else if (evt.type === 'activeSpeaker') {
      const d = evt.data || {};
      const uid = Number(d.peerId || d.userId || (typeof d.peerId === 'string' ? d.peerId.split('_')[0] : 0)) || null;
      state.activeSpeakerUid = uid;
      document.querySelectorAll('.member-row[data-member-uid]').forEach((row) => {
        row.classList.toggle('speaking', uid != null && Number(row.dataset.memberUid) === uid);
      });
      clearTimeout(state.activeSpeakerTimer);
      if (uid != null) {
        state.activeSpeakerTimer = setTimeout(() => {
          state.activeSpeakerUid = null;
          document.querySelectorAll('.member-row.speaking').forEach((r) => r.classList.remove('speaking'));
        }, 2500);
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
      if (evt.status === 'available') {
        const skipped = (() => { try { return localStorage.getItem('rave_skipped_update') || ''; } catch { return ''; } })();
        if (!evt.silent || skipped !== evt.latestTag) {
          state.pendingUpdate = evt;
          const m = $('update-modal');
          if (m) {
            $('upd-modal-ver').textContent = evt.currentVersion ? `${evt.currentVersion} → ${evt.latestTag}` : (evt.latestTag || '');
            $('upd-modal-notes').textContent = (evt.notes || evt.message || 'Новая версия Rave-Rust готова к установке.').trim();
            const st = $('upd-modal-status');
            if (st) st.classList.add('hidden');
            const inst = $('btn-upd-install');
            if (inst) { inst.disabled = false; inst.textContent = evt.downloadUrl ? 'Обновить сейчас' : 'Открыть релиз'; }
            m.classList.remove('hidden');
          }
        }
        if (!evt.silent) showToast(evt.message, 'ok');
      } else if (evt.status === 'upToDate' && !evt.silent) {
        showToast(evt.message, 'info');
      }
    } else if (evt.type === 'updateDownloaded') {
      const relBtn = $('btn-open-releases');
      if (relBtn) { relBtn.disabled = false; relBtn.textContent = 'Открыть'; }
      const inst = $('btn-upd-install');
      if (inst) { inst.disabled = false; inst.textContent = evt.ok ? 'Запущено' : 'Открыть релиз'; }
      const st = $('upd-modal-status');
      if (st) { st.textContent = evt.message || 'Готово'; st.classList.remove('hidden'); }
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
    const delLike = e.target.closest('[data-del-like-id]');
    if (delLike) { e.stopPropagation(); send({ cmd: 'delete_like', likeId: delLike.dataset.delLikeId }); return; }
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
      const prov = hCard.dataset.historyProvider || 'web';
      const resumeS = Math.max(0, Number(hCard.dataset.historyResume || 0));
      if (url && !state.creatingRoom) {
        state.creatingRoom = true;
        state.pendingResumeSeek = resumeS >= 5 ? { key: canonicalResumeKey(url), posMs: resumeS * 1000, setAt: Date.now() } : null;
        showToast(resumeS >= 5 ? `Продолжаем с ${fmtTime(resumeS)}…` : 'Создаём комнату из истории…', 'info');
        if (parseYouTubeId(url)) send({ cmd: 'create_youtube_room', url });
        else send({ cmd: 'create_provider_room', provider: prov, url });
      }
      return;
    }
    const card = e.target.closest('.room-card');
    if (!card) return;
    const mesh = state.meshMap.get(card.dataset.id);
    if (mesh) send({ cmd: 'join_mesh', id: mesh.id, meta: mesh });
  });
  const PROVIDER_META = {
    youtube: {
      title: 'YouTube',
      homeUrl: 'https://www.youtube.com',
      searchUrl: (q) => 'https://www.youtube.com/results?search_query=' + encodeURIComponent(q),
      placeholder: 'Поиск видео YouTube или вставьте ссылку…',
      hint: 'Найдите видео ниже или вставьте ссылку YouTube.',
      browseLabel: 'Открыть YouTube',
      filterable: true,
    },
    web: {
      title: 'WEB',
      homeUrl: 'https://www.google.com',
      searchUrl: (q) => 'https://www.google.com/search?q=' + encodeURIComponent(q),
      placeholder: 'Поиск в Google или вставьте ссылку (https://…)…',
      hint: 'Откройте Google во встроенном окне, выберите видео на любом сайте и нажмите «Создать комнату».',
      browseLabel: 'Найти в Google',
      filterable: false,
    },
    vk: {
      title: 'VK Видео',
      homeUrl: 'https://vkvideo.ru',
      searchUrl: (q) => 'https://vkvideo.ru/?q=' + encodeURIComponent(q),
      placeholder: 'Ссылка vkvideo.ru/video-… или поиск…',
      hint: 'Вставьте ссылку на видео ВК или откройте VK Видео во встроенном окне.',
      browseLabel: 'Открыть VK Видео',
      filterable: true,
    },
    rutube: {
      title: 'Rutube',
      homeUrl: 'https://rutube.ru',
      searchUrl: (q) => 'https://rutube.ru/search/?query=' + encodeURIComponent(q),
      placeholder: 'Ссылка rutube.ru/video/… или поиск…',
      hint: 'Вставьте ссылку Rutube или найдите видео во встроенном окне.',
      browseLabel: 'Открыть Rutube',
      filterable: true,
    },
    soundcloud: {
      title: 'SoundCloud',
      homeUrl: 'https://soundcloud.com/discover',
      searchUrl: (q) => 'https://soundcloud.com/search?q=' + encodeURIComponent(q),
      placeholder: 'Ссылка soundcloud.com/… или поиск трека…',
      hint: 'Вставьте ссылку на трек/сет или откройте SoundCloud.',
      browseLabel: 'Открыть SoundCloud',
      filterable: true,
    },
    twitch: {
      title: 'Twitch',
      homeUrl: 'https://www.twitch.tv',
      searchUrl: (q) => 'https://www.twitch.tv/search?term=' + encodeURIComponent(q),
      placeholder: 'Ссылка twitch.tv/… или поиск стрима…',
      hint: 'Вставьте ссылку на канал/VOD или откройте Twitch.',
      browseLabel: 'Открыть Twitch',
      filterable: true,
    },
    x: {
      title: 'X',
      homeUrl: 'https://x.com/explore',
      searchUrl: (q) => 'https://x.com/search?q=' + encodeURIComponent(q),
      placeholder: 'Ссылка x.com/… с видео…',
      hint: 'Вставьте ссылку на пост с видео или откройте X.',
      browseLabel: 'Открыть X',
      filterable: false,
    },
    netflix: {
      title: 'Netflix',
      homeUrl: 'https://www.netflix.com',
      searchUrl: (q) => 'https://www.netflix.com/search?q=' + encodeURIComponent(q),
      placeholder: 'Ссылка netflix.com/watch/…',
      hint: 'Вставьте ссылку или откройте Netflix во встроенном окне.',
      browseLabel: 'Открыть Netflix',
      filterable: false,
    },
    prime: {
      title: 'Prime Video',
      homeUrl: 'https://www.primevideo.com',
      searchUrl: (q) => 'https://www.primevideo.com/search?phrase=' + encodeURIComponent(q),
      placeholder: 'Ссылка primevideo.com/…',
      hint: 'Вставьте ссылку или откройте Prime Video во встроенном окне.',
      browseLabel: 'Открыть Prime Video',
      filterable: false,
    },
    hbo: {
      title: 'HBO Max',
      homeUrl: 'https://www.max.com',
      searchUrl: (q) => 'https://www.max.com/search?q=' + encodeURIComponent(q),
      placeholder: 'Ссылка max.com/…',
      hint: 'Вставьте ссылку или откройте Max во встроенном окне.',
      browseLabel: 'Открыть Max',
      filterable: false,
    },
    crunchyroll: {
      title: 'Crunchyroll',
      homeUrl: 'https://www.crunchyroll.com',
      searchUrl: (q) => 'https://www.crunchyroll.com/search?q=' + encodeURIComponent(q),
      placeholder: 'Ссылка crunchyroll.com/watch/…',
      hint: 'Вставьте ссылку на серию или откройте Crunchyroll.',
      browseLabel: 'Открыть Crunchyroll',
      filterable: false,
    },
    tubi: {
      title: 'Tubi',
      homeUrl: 'https://tubitv.com',
      searchUrl: (q) => 'https://tubitv.com/search/' + encodeURIComponent(q),
      placeholder: 'Ссылка tubitv.com/movies/…',
      hint: 'Вставьте ссылку или откройте Tubi во встроенном окне.',
      browseLabel: 'Открыть Tubi',
      filterable: false,
    },
    playlist: {
      title: 'Playlist',
      homeUrl: 'https://www.youtube.com',
      searchUrl: (q) => 'https://www.youtube.com/results?search_query=' + encodeURIComponent(q),
      placeholder: 'Ссылка на YouTube плейлист или видео…',
      hint: 'Вставьте ссылку или откройте YouTube, чтобы выбрать плейлист.',
      browseLabel: 'Открыть YouTube',
      filterable: false,
    },
    drive: {
      title: 'Google Drive',
      homeUrl: 'https://drive.google.com',
      searchUrl: (q) => 'https://drive.google.com/drive/search?q=' + encodeURIComponent(q),
      placeholder: 'Ссылка drive.google.com/file/d/…',
      hint: 'Вставьте ссылку на видеофайл или откройте Google Drive.',
      browseLabel: 'Открыть Drive',
      filterable: false,
    },
    'rave-dj': {
      title: 'rave DJ',
      homeUrl: 'https://rave.dj',
      searchUrl: (q) => 'https://rave.dj',
      placeholder: 'Ссылка rave.dj/…',
      hint: 'Создайте микс в rave.dj и нажмите «Создать комнату».',
      browseLabel: 'Открыть rave.dj',
      filterable: false,
    },
  };

  function isLikelyUrl(val) {
    const t = String(val || '').trim();
    if (/^https?:\/\//i.test(t)) return true;
    return !t.includes(' ') && /^[a-z0-9.-]+\.[a-z]{2,}(\/.*)?$/i.test(t);
  }

  function applyLobbyChip(clicked) {
    state.activeChip = clicked || 'all';
    const shelf = $('lobby-chips');
    if (shelf) shelf.classList.toggle('has-filter', state.activeChip !== 'all');
    document.querySelectorAll('#lobby-chips .chip').forEach((el) => {
      const active = el.dataset.chip === state.activeChip;
      el.classList.toggle('active', active);
      el.setAttribute('aria-selected', active ? 'true' : 'false');
    });
    const clearBtn = $('btn-clear-chip');
    if (clearBtn) {
      const showClear = state.activeChip !== 'all';
      clearBtn.classList.toggle('hidden', !showClear);
      if (showClear) {
        const meta = PROVIDER_META[state.activeChip];
        $('chip-clear-label').textContent = state.activeChip === 'fav' ? 'Likes'
          : state.activeChip === 'history' ? 'History'
          : state.activeChip === 'live' ? 'LIVE'
          : (meta ? meta.title : state.activeChip);
      }
    }
    if (state.activeChip === 'history') {
      state.historyLoading = true;
      state.historyError = null;
      send({ cmd: 'list_history' });
    }
    renderLobby();
  }

  function closeCreatePopover() {
    $('create-room-popover').classList.add('hidden');
    $('btn-create-room').setAttribute('aria-expanded', 'false');
  }

  function openCreatePopover(provider, tileEl) {
    const key = PROVIDER_META[provider] ? provider : 'youtube';
    const meta = PROVIDER_META[key];
    state.createProvider = key;
    state.ytSearchReqId += 1;
    state.ytSearchItems = [];
    renderYtSearch();
    const logoBox = $('create-room-logo');
    const srcSvg = (tileEl || document.querySelector(`#lobby-chips .chip[data-chip="${key}"]`))?.querySelector('svg');
    logoBox.innerHTML = srcSvg ? srcSvg.outerHTML : '';
    logoBox.classList.toggle('hidden', !srcSvg);
    $('create-room-title').textContent = `Новая комната • ${meta.title}`;
    const hintEl = $('create-room-hint');
    hintEl.textContent = meta.hint || '';
    hintEl.classList.toggle('hidden', !meta.hint);
    const inp = $('create-room-url');
    inp.value = '';
    inp.placeholder = meta.placeholder;
    const filterBtn = $('btn-create-room-filter');
    filterBtn.classList.toggle('hidden', !meta.filterable);
    filterBtn.textContent = meta.filterable ? `Комнаты ${meta.title}` : 'Комнаты';
    const browseBtn = $('btn-create-room-browse');
    browseBtn.classList.remove('hidden');
    browseBtn.textContent = meta.browseLabel;
    const submitBtn = $('btn-create-room-submit');
    submitBtn.disabled = false;
    submitBtn.textContent = key === 'web' ? 'Создать по URL' : 'Создать';
    $('create-room-popover').classList.remove('hidden');
    $('btn-create-room').setAttribute('aria-expanded', 'true');
    inp.focus();
  }

  function openPickerForCurrent(queryOrUrl) {
    const key = state.createProvider || 'web';
    const meta = PROVIDER_META[key] || PROVIDER_META.web;
    const q = String(queryOrUrl || '').trim();
    const target = q
      ? (isLikelyUrl(q) ? (/^https?:\/\//i.test(q) ? q : 'https://' + q) : meta.searchUrl(q))
      : meta.homeUrl;
    closeCreatePopover();
    send({ cmd: 'open_provider_picker', provider: key, title: meta.title, url: target });
  }

  $('btn-clear-chip')?.addEventListener('click', () => applyLobbyChip('all'));
  $('btn-create-room-filter')?.addEventListener('click', () => {
    const key = state.createProvider || 'all';
    closeCreatePopover();
    applyLobbyChip(key);
  });
  $('btn-create-room-browse')?.addEventListener('click', () => {
    openPickerForCurrent($('create-room-url').value);
  });

  function openInlineProvider(provider, tileEl, queryOrUrl) {
    const key = PROVIDER_META[provider] ? provider : 'web';
    const meta = PROVIDER_META[key];
    state.createProvider = key;
    closeCreatePopover();
    const q = String(queryOrUrl || '').trim();
    const target = q
      ? (isLikelyUrl(q) ? (/^https?:\/\//i.test(q) ? q : 'https://' + q) : meta.searchUrl(q))
      : meta.homeUrl;
    const srcSvg = (tileEl || document.querySelector(`#lobby-chips .chip[data-chip="${key}"]`))?.querySelector('svg');
    const logoBox = $('browse-logo');
    if (logoBox) {
      logoBox.innerHTML = srcSvg ? srcSvg.outerHTML : '';
      logoBox.classList.toggle('hidden', !srcSvg);
    }
    const fBtn = $('btn-browse-filter');
    if (fBtn) {
      fBtn.classList.toggle('hidden', !meta.filterable);
      fBtn.textContent = meta.filterable ? `Комнаты ${meta.title}` : 'Комнаты';
    }
    const urlInp = $('browse-url-input');
    if (urlInp) urlInp.value = target;
    send({ cmd: 'open_provider_picker', provider: key, title: meta.title, url: target });
  }

  $('lobby-chips').addEventListener('click', (e) => {
    e.stopPropagation();
    const chip = e.target.closest('.chip');
    if (!chip) return;
    const clicked = chip.dataset.chip || 'all';
    if (clicked === 'fav' || clicked === 'history' || clicked === 'live') {
      closeCreatePopover();
      applyLobbyChip(state.activeChip === clicked ? 'all' : clicked);
      return;
    }
    openInlineProvider(clicked, chip, '');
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
    const link = e.target.closest('[data-ext-url]');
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
  $('btn-upm-report')?.addEventListener('click', () => {
    const uid = state.viewingProfileUid;
    closeUserProfile();
    if (uid) send({ cmd: 'report_abuse', userId: uid, reason: 'inappropriate' });
  });
  $('btn-queue-vote')?.addEventListener('click', () => {
    const url = $('room-queue-url').value.trim();
    if (!url) return;
    send({ cmd: 'cast_vote', url });
  });
  $('btn-queue-clear-vote')?.addEventListener('click', () => {
    send({ cmd: 'clear_vote' });
  });
  $('room-queue-list')?.addEventListener('click', (e) => {
    const vb = e.target.closest('[data-vote-url]');
    if (vb) send({ cmd: 'cast_vote', url: vb.dataset.voteUrl });
  });
  function applyPlayerVolume() {
    const vol = Math.max(0, Math.min(1, Number(state.playerVolume)));
    const muted = !!state.playerMuted || vol === 0;
    const pct = Math.round(vol * 100);
    const muteBtn = $('btn-player-mute');
    if (muteBtn) {
      muteBtn.style.opacity = muted ? '0.45' : '1';
      muteBtn.setAttribute('aria-pressed', muted ? 'true' : 'false');
    }
    const vid = $('video-stage')?.querySelector('#direct-video');
    if (vid) { vid.volume = vol; vid.muted = muted; return; }
    const iframe = $('video-stage')?.querySelector('iframe');
    if (!iframe || !iframe.contentWindow) return;
    const src = iframe.getAttribute('src') || '';
    const cw = iframe.contentWindow;
    if (src.includes('youtube.com/embed/')) {
      try {
        cw.postMessage(JSON.stringify({ event: 'command', func: muted ? 'mute' : 'unMute', args: [] }), 'https://www.youtube.com');
        cw.postMessage(JSON.stringify({ event: 'command', func: 'setVolume', args: [pct] }), 'https://www.youtube.com');
      } catch {}
    } else if (src.includes('vk.com/video_ext.php') || src.includes('vkvideo.ru/video_ext.php') || src.includes('vk.ru/video_ext.php')) {
      try {
        cw.postMessage(JSON.stringify({ js_api: 1, method: muted ? 'mute' : 'unmute' }), '*');
        cw.postMessage(JSON.stringify({ js_api: 1, method: 'setVolume', volume: muted ? 0 : vol }), '*');
      } catch {}
    } else if (src.includes('rutube.ru/play/embed/')) {
      try {
        cw.postMessage(JSON.stringify({ type: muted ? 'player:mute' : 'player:unMute', data: {} }), 'https://rutube.ru');
        cw.postMessage(JSON.stringify({ type: 'player:setVolume', data: { volume: muted ? 0 : pct } }), 'https://rutube.ru');
      } catch {}
    } else if (src.includes('player.vimeo.com/video/')) {
      try { cw.postMessage(JSON.stringify({ method: 'setVolume', value: muted ? 0 : vol }), 'https://player.vimeo.com'); } catch {}
    } else if (src.includes('w.soundcloud.com/player/')) {
      try { cw.postMessage(JSON.stringify({ method: 'setVolume', value: muted ? 0 : pct }), 'https://w.soundcloud.com'); } catch {}
    }
  }
  $('rng-player-vol')?.addEventListener('input', (e) => {
    const v = Math.max(0, Math.min(100, Number(e.target.value) || 0)) / 100;
    state.playerVolume = v;
    state.playerMuted = v === 0;
    applyPlayerVolume();
  });
  $('btn-player-mute')?.addEventListener('click', () => {
    state.playerMuted = !state.playerMuted;
    const slider = $('rng-player-vol');
    if (!state.playerMuted && state.playerVolume === 0) {
      state.playerVolume = 1;
      if (slider) slider.value = '100';
    }
    applyPlayerVolume();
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
      if (btn.dataset.win === 'fullscreen') {
        if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
        else document.documentElement.requestFullscreen().catch(() => {});
        return;
      }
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
      if ($('update-modal') && !$('update-modal').classList.contains('hidden')) {
        $('update-modal').classList.add('hidden');
        return;
      }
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
      if ($('browse-bar') && !$('browse-bar').classList.contains('hidden')) {
        send({ cmd: 'close_provider_picker' });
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
    } else if ((e.key === 'ArrowLeft' || e.key === 'ArrowRight') && !inInput && state.room?.active && state.room.role === 'host') {
      e.preventDefault();
      const delta = e.key === 'ArrowRight' ? 10_000 : -10_000;
      const maxMs = state.room.durMs > 0 ? state.room.durMs : Number.MAX_SAFE_INTEGER;
      const nextMs = Math.max(0, Math.min(maxMs, (state.room.posMs || 0) + delta));
      send({ cmd: 'set_playback', posMs: nextMs, play: !!state.room.play });
    } else if (e.key.toLowerCase() === 'm' && !inInput && state.room?.active) {
      $('btn-player-mute')?.click();
    } else if (e.key.toLowerCase() === 'f' && !inInput && state.room?.active) {
      document.body.classList.toggle('room-fullscreen');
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
    if (!state.auth?.signedIn || state.dmMsgInFlight || Date.now() < state.dmBackoffUntil) return;
    if (!document.hidden && !state.room?.active && state.homeTab === 'friends' && state.friendsSubTab === 'dm' && state.activeDmThreadId) {
      state.dmMsgInFlight = true;
      send({ cmd: 'load_dm_messages', threadId: state.activeDmThreadId });
    }
  }, 12_000);
  // Rate-limit-safe background DM thread polling (90s, skips hidden/room/backoff/in-flight).
  setInterval(() => {
    if (!state.auth?.signedIn || document.hidden || state.room?.active || state.dmInFlight || Date.now() < state.dmBackoffUntil) return;
    state.dmInFlight = true;
    send({ cmd: 'list_dm_threads' });
  }, 90_000);
  setInterval(() => {
    if (state.auth?.signedIn && !state.room?.active && !document.hidden && !state.loadingMeshes && !state.loadingMore && !state.serverSearchActive && state.activeChip !== 'history' && state.activeChip !== 'fav' && state.sections.public.length <= 24) {
      requestAllMeshes(true);
    }
  }, 90_000);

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
    const bioEl = $('set-edit-bio');
    if (bioEl && bioEl.value.trim()) {
      send({ cmd: 'update_bio', bio: bioEl.value.trim() });
    }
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
      const micId = localStorage.getItem('rave_audio_in') || '';
      const audioConstraints = { noiseSuppression: true, echoCancellation: true, autoGainControl: true };
      if (micId) audioConstraints.deviceId = { ideal: micId };
      const stream = await navigator.mediaDevices.getUserMedia({ audio: audioConstraints });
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

  // Original Rave right-panel welcome controls (privacy pills, invite link, quick user search)
  $('rw-privacy-row')?.addEventListener('click', (e) => {
    const btn = e.target.closest('[data-rw-priv]');
    if (!btn) return;
    const mode = btn.dataset.rwPriv;
    document.querySelectorAll('#rw-privacy-row .rw-priv-btn').forEach((b) => {
      b.classList.toggle('active', b === btn);
    });
    const isPublic = mode === 'public';
    const isLocal = mode === 'public' || mode === 'local';
    const isFriend = mode === 'public' || mode === 'friends';
    if ($('rs-public')) $('rs-public').checked = isPublic;
    if ($('rs-local')) $('rs-local').checked = isLocal;
    if ($('rs-friend')) $('rs-friend').checked = isFriend;
    send({
      cmd: 'update_room_settings',
      isPublic,
      isFriend,
      isLocal,
      playMode: $('rs-playmode')?.value || 'ALL',
      voipMode: $('rs-voipmode')?.value || 'ALL',
    });
  });
  $('rw-invite-link')?.addEventListener('click', () => {
    $('btn-copy-invite')?.click();
  });
  $('rw-user-search')?.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      $('btn-room-invite')?.click();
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
    const lm = e.target.closest('[data-local-mute-uid]');
    if (lm) {
      const uid = Number(lm.dataset.localMuteUid);
      const next = !state.localMutedUids.has(uid);
      if (next) state.localMutedUids.add(uid); else state.localMutedUids.delete(uid);
      lm.classList.toggle('muted-local', next);
      lm.title = next ? 'Включить голос участника (для себя)' : 'Заглушить участника (для себя)';
      state.rtcConsumers.forEach((el, k) => {
        if (String(k).startsWith(`${uid}:`) || String(el.dataset?.uid || '') === String(uid)) el.muted = next;
      });
      showToast(next ? 'Участник заглушён для вас' : 'Звук участника включён', 'info');
      return;
    }
    const pr = e.target.closest('[data-promote-uid]');
    if (pr) { send({ cmd: 'transfer_leadership', userId: Number(pr.dataset.promoteUid) }); return; }
    const mute = e.target.closest('[data-mute-uid]');
    if (mute) {
      send({ cmd: 'mute_user', userId: Number(mute.dataset.muteUid), mute: true });
      return;
    }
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

  // YouTube live search inside create-room popover; other providers use the built-in browser picker
  let ytSearchTimer = null;
  $('create-room-url').addEventListener('input', (e) => {
    clearTimeout(ytSearchTimer);
    const val = e.target.value.trim();
    if (state.createProvider !== 'youtube' || parseYouTubeId(val) || val.length < 2) {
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

  // Create room popover (+)
  $('btn-create-room').addEventListener('click', (e) => {
    e.stopPropagation();
    const pop = $('create-room-popover');
    if (pop.classList.contains('hidden')) {
      openCreatePopover(state.createProvider || 'youtube');
    } else {
      closeCreatePopover();
    }
  });
  $('btn-create-room-cancel').addEventListener('click', closeCreatePopover);
  $('create-room-form').addEventListener('submit', (e) => {
    e.preventDefault();
    if (state.creatingRoom) return;
    const val = $('create-room-url').value.trim();
    const prov = state.createProvider || 'youtube';
    if (!val) {
      openPickerForCurrent('');
      return;
    }
    if (parseYouTubeId(val)) {
      state.creatingRoom = true;
      $('btn-create-room-submit').disabled = true;
      $('btn-create-room-submit').textContent = 'Создание…';
      send({ cmd: 'create_youtube_room', url: val });
      return;
    }
    if (isLikelyUrl(val)) {
      state.creatingRoom = true;
      $('btn-create-room-submit').disabled = true;
      $('btn-create-room-submit').textContent = 'Создание…';
      send({ cmd: 'create_provider_room', provider: prov, url: val });
      return;
    }
    if (prov === 'youtube') {
      state.ytSearchTarget = 'create';
      state.ytSearchReqId += 1;
      send({ cmd: 'search_youtube', query: val, reqId: state.ytSearchReqId });
      return;
    }
    openPickerForCurrent(val);
  });
  document.addEventListener('click', (e) => {
    if (!e.target.closest('#create-room-popover, #btn-create-room, #lobby-chips .chip')) {
      closeCreatePopover();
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


  function renderRoomQueueList() {
    const listEl = $('room-queue-list');
    const emptyEl = $('room-queue-empty');
    if (!listEl || !emptyEl) return;
    const items = state.roomQueue || [];
    emptyEl.classList.toggle('hidden', items.length > 0);
    listEl.classList.add('queue-vote-grid');
    listEl.innerHTML = items.slice(0, 20).map((it) => {
      const url = safeHttpUrl(it.url || it.videoUrl || '') || '';
      const thumb = safeHttpUrl(it.thumbnail || it.thumb || '') || '';
      const title = it.title || it.videoTitle || url || 'Видео';
      const votes = Number(it.votes || it.voteCount || 0);
      return `<div class="queue-item-row">
        ${thumb ? `<img class="queue-item-thumb" src="${esc(thumb)}" alt="" loading="lazy" />` : ''}
        <div class="queue-item-meta">
          <div class="queue-item-title">${esc(title)}</div>
          ${votes > 0 ? `<div class="queue-item-sub"><span class="queue-vote-badge">★ ${votes}</span></div>` : ''}
        </div>
        ${url ? `<button type="button" class="settings-button queue-vote-btn" data-vote-url="${esc(url)}">Голос</button>` : ''}
      </div>`;
    }).join('');
  }

  function renderQueueYtSearch() {
    const box = $('queue-yt-results');
    if (!box) return;
    const items = state.ytSearchItems || [];
    box.classList.toggle('hidden', items.length === 0);
    box.innerHTML = items.map((it) => `
      <div class="yt-res-row queue-yt-row">
        ${safeHttpUrl(it.thumbnail) ? `<img class="yt-res-thumb" src="${esc(safeHttpUrl(it.thumbnail))}" alt="" loading="lazy" />` : `<span class="yt-res-thumb" aria-hidden="true"></span>`}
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

  function renderRecents() {
    const sec = $('friends-recents-section');
    const listEl = $('friends-recents-list');
    const cntEl = $('friends-recents-count');
    if (!sec || !listEl || !cntEl) return;
    const friendIds = new Set((state.friends || []).map((f) => Number(f.id)));
    const myId = Number(state.auth?.session?.userId);
    const items = (state.recents || []).filter((u) => Number(u.id) !== myId && !friendIds.has(Number(u.id))).slice(0, 24);
    sec.classList.toggle('hidden', items.length === 0);
    cntEl.textContent = String(items.length);
    listEl.innerHTML = items.map((f) => {
      const sub = f.handle ? `@${f.handle.replace(/^@/, '')}` : (f.country ? f.country.toUpperCase() : 'Недавний просмотр');
      return `<div class="friend-card">
        <button type="button" class="friend-av-btn" data-profile-uid="${esc(f.id)}" data-profile-name="${esc(f.name)}" data-profile-av="${esc(f.avatar || '')}" title="Открыть профиль">
          <div class="friend-av-wrap">${avatarHtml(f.name, f.avatar, 'avatar-md', false)}</div>
        </button>
        <div class="friend-meta">
          <div class="friend-name">${esc(f.name)}</div>
          <div class="friend-sub">${esc(sub)}</div>
        </div>
        <div class="friend-card-actions">
          <button type="button" class="friend-icon-btn" data-dm-uid="${esc(f.id)}" title="Написать" aria-label="Написать">${ICO_MAIL}</button>
          <button type="button" class="friend-act-btn" data-add-uid="${esc(f.id)}">Добавить</button>
        </div>
      </div>`;
    }).join('');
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
    const hBtn = $('dm-chat-head-btn');
    const hAv = $('dm-chat-head-av');
    if (hBtn) {
      const canOpen = !!(thr && thr.peer_id);
      hBtn.disabled = !canOpen;
      hBtn.dataset.profileUid = canOpen ? String(thr.peer_id) : '';
      hBtn.dataset.profileName = thr?.peer_name || '';
      hBtn.dataset.profileAv = thr?.peer_avatar || '';
    }
    if (hAv) {
      if (thr) {
        hAv.innerHTML = avatarHtml(thr.peer_name, thr.peer_avatar, 'avatar-sm', false);
        hAv.classList.remove('hidden');
      } else {
        hAv.innerHTML = '';
        hAv.classList.add('hidden');
      }
    }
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
      const delBtn = own && m.id ? `<button type="button" class="dm-msg-del" data-del-dm="${esc(m.id)}" title="Удалить сообщение" aria-label="Удалить сообщение">${ICO_CLOSE}</button>` : '';
      return `<div class="dm-msg${own ? ' own' : ''}${grouped ? ' grouped' : ''}">${delBtn}${linkifyEscaped(m.text)}${imgHtml}${tsStr ? `<div class="dm-msg-time">${tsStr}</div>` : ''}</div>`;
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
        ${safeHttpUrl(it.thumbnail) ? `<img class="yt-res-thumb" src="${esc(safeHttpUrl(it.thumbnail))}" alt="" loading="lazy" />` : `<span class="yt-res-thumb" aria-hidden="true"></span>`}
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
  $('dm-messages-list')?.addEventListener('click', (e) => {
    const del = e.target.closest('[data-del-dm]');
    if (!del || !state.activeDmThreadId) return;
    send({ cmd: 'delete_dm_message', threadId: state.activeDmThreadId, messageId: del.dataset.delDm });
  });
  $('friends-recents-list')?.addEventListener('click', (e) => {
    const dm = e.target.closest('[data-dm-uid]');
    if (dm) { send({ cmd: 'open_dm', userId: Number(dm.dataset.dmUid) }); return; }
    const add = e.target.closest('[data-add-uid]');
    if (add) { add.disabled = true; send({ cmd: 'friend_action', userId: Number(add.dataset.addUid), action: 'add' }); }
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
  // Categorized Rave Emoji Picker
  const EMOJI_CATS = [
    { key: 'top', label: 'Частые', list: ['😂', '❤️', '🔥', '😭', '👍', '😍', '😎', '🤯', '👀', '✨', '💀', '🎬', '🍿', '🎉', '🙌', '💯', '🤝', '🫶'] },
    { key: 'react', label: 'Реакции', list: ['👏', '🙏', '👌', '✌️', '🤞', '🤙', '💪', '🫡', '🤔', '😮', '😱', '🤬', '🥳', '😴', '🤢', '😈', '🤡', '👻'] },
    { key: 'mood', label: 'Эмоции', list: ['🥰', '😘', '🥺', '😅', '🤣', '😊', '😇', '🙃', '😉', '😌', '😋', '😜', '🤪', '🤩', '😏', '😔', '😢', '💔'] },
  ];
  const emojiPop = $('emoji-popover');
  const renderEmojiPop = (catKey = 'top') => {
    const cat = EMOJI_CATS.find((c) => c.key === catKey) || EMOJI_CATS[0];
    emojiPop.innerHTML = `<div class="emoji-tabs">${EMOJI_CATS.map((c) => `<button type="button" class="emoji-tab-btn${c.key === cat.key ? ' active' : ''}" data-ecat="${c.key}">${c.label}</button>`).join('')}</div><div class="emoji-grid">${cat.list.map((em) => `<button type="button" class="emoji-item" data-em="${em}">${em}</button>`).join('')}</div>`;
  };
  renderEmojiPop('top');
  emojiPop.addEventListener('click', (e) => {
    const tab = e.target.closest('[data-ecat]');
    if (tab) { e.stopPropagation(); renderEmojiPop(tab.dataset.ecat); }
  });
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

  // Wave 5: Login legal/help links
  document.addEventListener('click', (e) => {
    const ext = e.target.closest('[data-ext-url]');
    if (!ext) return;
    const url = ext.dataset.extUrl;
    if (url) send({ cmd: 'open_external', url });
  });

  // Wave 5: Shared image file -> base64 helper (JPEG/PNG/WebP up to 5 MB)
  function readImageFileBase64(file, cb) {
    if (!file) return;
    let mime = String(file.type || '').toLowerCase();
    if (!mime && file.name) {
      const ext = String(file.name).split('.').pop().toLowerCase();
      if (ext === 'jpg' || ext === 'jpeg') mime = 'image/jpeg';
      else if (ext === 'png') mime = 'image/png';
      else if (ext === 'webp') mime = 'image/webp';
    }
    if (!['image/jpeg', 'image/jpg', 'image/png', 'image/webp'].includes(mime)) {
      showToast('Поддерживаются только JPG, PNG и WebP.', 'err');
      return;
    }
    if (file.size > 5 * 1024 * 1024) {
      showToast('Файл слишком большой (макс. 5 МБ).', 'err');
      return;
    }
    const reader = new FileReader();
    reader.onload = () => {
      const res = String(reader.result || '');
      const comma = res.indexOf(',');
      if (comma < 0) return;
      cb(mime === 'image/jpg' ? 'image/jpeg' : mime, res.slice(comma + 1));
    };
    reader.readAsDataURL(file);
  }

  $('btn-chat-img')?.addEventListener('click', () => {
    if (!state.room?.active) return;
    $('chat-img-file')?.click();
  });
  $('chat-img-file')?.addEventListener('change', (e) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    readImageFileBase64(file, (mime, data) => {
      const caption = $('chat-input')?.value.trim() || '';
      const replyId = state.replyTarget?.extId || state.replyTarget?.id || null;
      send({ cmd: 'send_chat_image', mime, data, text: caption, replyId });
      if ($('chat-input')) $('chat-input').value = '';
      setReplyTarget(null);
      send({ cmd: 'typing', active: false });
    });
  });

  $('btn-dm-img')?.addEventListener('click', () => {
    if (!state.activeDmThreadId) return;
    $('dm-img-file')?.click();
  });
  $('dm-img-file')?.addEventListener('change', (e) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    const tid = state.activeDmThreadId;
    if (!tid) return;
    readImageFileBase64(file, (mime, data) => {
      const caption = $('dm-send-input')?.value.trim() || '';
      send({ cmd: 'send_dm_image', threadId: tid, mime, data, text: caption });
      if ($('dm-send-input')) $('dm-send-input').value = '';
    });
  });

  // v0.66.0: Browse history, smart video detection, Home/Paste, and Player Resync
  const BROWSE_HIST_KEY = 'rave_browse_history';
  function loadBrowseHistory() {
    try {
      const arr = JSON.parse(localStorage.getItem(BROWSE_HIST_KEY) || '[]');
      return Array.isArray(arr) ? arr.filter((x) => typeof x === 'string' && x.trim()).slice(0, 15) : [];
    } catch { return []; }
  }
  function saveBrowseHistory(entry) {
    const clean = String(entry || '').trim();
    if (!clean || /^about:/i.test(clean)) return;
    const list = [clean, ...loadBrowseHistory().filter((x) => x !== clean)].slice(0, 15);
    try { localStorage.setItem(BROWSE_HIST_KEY, JSON.stringify(list)); } catch {}
    renderBrowseHistory();
  }
  function renderBrowseHistory() {
    const dl = $('browse-history-list');
    if (!dl) return;
    dl.innerHTML = loadBrowseHistory().map((u) => `<option value="${esc(u)}"></option>`).join('');
  }
  function isAutoVideoUrlClient(raw) {
    const s = safeHttpUrl(raw);
    if (!s) return false;
    return Boolean(
      parseYouTubeId(s) || parseVkVideoEmbed(s) || parseRutubeId(s) ||
      /twitch\.tv\/videos\/\d{5,}/i.test(s) || /vimeo\.com\/\d{5,}/i.test(s) ||
      /netflix\.com\/watch\//i.test(s) || /crunchyroll\.com\/.*\/watch\//i.test(s) ||
      /tubitv\.com\/(movies|tv-shows)\//i.test(s)
    );
  }
  function updateBrowseCreateBadge(url) {
    const btn = $('btn-browse-create');
    if (!btn) return;
    const isVid = isAutoVideoUrlClient(url);
    btn.classList.toggle('is-video', isVid);
    btn.textContent = isVid ? '▶ Запустить видео' : 'Создать комнату';
  }
  function forceResyncRoomPlayer() {
    if (!state.room?.active) return;
    state.lastYtState = null;
    state.lastYtPosMs = -999999;
    state.lastYtSyncAt = 0;
    const posMs = Number(state.room.posMs || 0);
    const play = !!state.room.play;
    syncActivePlayer(play, posMs);
    applyPlayerVolume();
  }

  // v0.58.0: Inline Rave browser top bar controls
  $('btn-browse-close')?.addEventListener('click', () => send({ cmd: 'close_provider_picker' }));
  $('btn-browse-back')?.addEventListener('click', () => send({ cmd: 'picker_nav', action: 'back' }));
  $('btn-browse-fwd')?.addEventListener('click', () => send({ cmd: 'picker_nav', action: 'fwd' }));
  $('btn-browse-reload')?.addEventListener('click', () => send({ cmd: 'picker_nav', action: 'reload' }));
  $('btn-browse-home')?.addEventListener('click', () => {
    const key = state.createProvider || 'web';
    const url = (PROVIDER_META[key] || PROVIDER_META.web).homeUrl;
    send({ cmd: 'picker_nav', action: 'go', url });
  });
  $('btn-browse-paste')?.addEventListener('click', async () => {
    try {
      const txt = (await navigator.clipboard.readText()).trim();
      if (!txt) return;
      const inp = $('browse-url-input');
      if (inp) inp.value = txt;
      if (isLikelyUrl(txt)) {
        const u = /^https?:\/\//i.test(txt) ? txt : `https://${txt}`;
        saveBrowseHistory(u);
        send({ cmd: 'picker_nav', action: 'go', url: u });
      } else {
        inp?.focus();
      }
    } catch {
      $('browse-url-input')?.focus();
      showToast('Нажмите Ctrl+V в адресной строке', 'info');
    }
  });
  $('browse-url-form')?.addEventListener('submit', (e) => {
    e.preventDefault();
    const val = $('browse-url-input')?.value.trim() || '';
    if (!val) return;
    saveBrowseHistory(val);
    $('browse-url-input')?.blur();
    send({ cmd: 'picker_nav', action: 'go', url: val });
  });
  $('btn-browse-filter')?.addEventListener('click', () => {
    const key = state.createProvider || 'all';
    send({ cmd: 'close_provider_picker' });
    applyLobbyChip(key);
  });
  $('btn-browse-create')?.addEventListener('click', () => {
    send({ cmd: 'picker_use_current' });
  });
  $('btn-player-resync')?.addEventListener('click', () => {
    forceResyncRoomPlayer();
    showToast('Плеер синхронизирован', 'ok');
  });
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden && state.room?.active) forceResyncRoomPlayer();
  });


  // v0.61.0: ProfileView Add Friend + Copy handle/ID
  $('btn-upm-friend')?.addEventListener('click', () => {
    const uid = state.viewingProfileUid;
    if (!uid) return;
    send({ cmd: 'request_friend', userId: uid });
    $('btn-upm-friend').disabled = true;
    $('btn-upm-friend').textContent = 'Отправлено';
  });
  $('upm-handle')?.addEventListener('click', () => {
    const txt = $('upm-handle')?.textContent?.trim() || '';
    if (!txt || txt === '—') return;
    send({ cmd: 'copy_text', text: txt });
  });

  // v0.61.0: Drag-and-drop & Ctrl+V clipboard paste photo upload in Room Chat & DM
  function bindImageDrop(paneEl, onFile) {
    if (!paneEl) return;
    let depth = 0;
    paneEl.addEventListener('dragenter', (e) => {
      if (![...(e.dataTransfer?.types || [])].includes('Files')) return;
      e.preventDefault(); depth += 1; paneEl.classList.add('drop-active');
    });
    paneEl.addEventListener('dragover', (e) => {
      if (![...(e.dataTransfer?.types || [])].includes('Files')) return;
      e.preventDefault();
    });
    paneEl.addEventListener('dragleave', () => {
      depth = Math.max(0, depth - 1);
      if (depth === 0) paneEl.classList.remove('drop-active');
    });
    paneEl.addEventListener('drop', (e) => {
      depth = 0; paneEl.classList.remove('drop-active');
      const file = [...(e.dataTransfer?.files || [])].find((f) => String(f.type || '').startsWith('image/') || /.(jpe?g|png|webp)$/i.test(f.name || ''));
      if (file) { e.preventDefault(); onFile(file); }
    });
  }
  const uploadRoomFile = (file) => readImageFileBase64(file, (mime, data) => {
    if (!state.room?.active) return;
    const caption = $('chat-input')?.value.trim() || '';
    const replyId = state.replyTarget?.extId || state.replyTarget?.id || null;
    send({ cmd: 'send_chat_image', mime, data, text: caption, replyId });
    if ($('chat-input')) $('chat-input').value = '';
    setReplyTarget(null);
    send({ cmd: 'typing', active: false });
  });
  // v0.68.0: Click quote to jump & flash + double-click message to reply
  $('room-chat-list')?.addEventListener('click', (e) => {
    const q = e.target.closest('.chat-reply-quote');
    if (!q) return;
    const list = $('room-chat-list');
    const tid = q.dataset.replyTarget || '';
    let target = tid ? [...list.querySelectorAll('.chat-msg')].find((el) => el.dataset.msgKey === tid) : null;
    if (!target && q.dataset.replySnippet) {
      const snip = q.dataset.replySnippet.trim().slice(0, 48).toLowerCase();
      if (snip) {
        target = [...list.querySelectorAll('.chat-msg')].find((el) => {
          if (el.contains(q)) return false;
          const t = el.querySelector('.chat-msg-text')?.textContent?.trim().toLowerCase() || '';
          return t && (t.includes(snip) || snip.includes(t));
        });
      }
    }
    if (target) {
      target.scrollIntoView({ behavior: 'smooth', block: 'center' });
      target.classList.remove('msg-flash');
      void target.offsetWidth;
      target.classList.add('msg-flash');
    }
  });
  $('room-chat-list')?.addEventListener('dblclick', (e) => {
    if (e.target.closest('button, a, img, .chat-reply-quote')) return;
    const msgEl = e.target.closest('.chat-msg');
    if (!msgEl) return;
    const btn = msgEl.querySelector('[data-reply-ext]');
    if (!btn) return;
    setReplyTarget({
      extId: btn.dataset.replyExt,
      name: btn.dataset.replyName,
      text: btn.dataset.replyText,
    });
    $('chat-input')?.focus();
  });
  const uploadDmFile = (file) => readImageFileBase64(file, (mime, data) => {
    const tid = state.activeDmThreadId;
    if (!tid) return;
    const caption = $('dm-send-input')?.value.trim() || '';
    send({ cmd: 'send_dm_image', threadId: tid, mime, data, text: caption });
    if ($('dm-send-input')) $('dm-send-input').value = '';
  });
  bindImageDrop($('room-chat-pane'), uploadRoomFile);
  bindImageDrop(document.querySelector('.dm-chat-pane'), uploadDmFile);
  $('chat-input')?.addEventListener('paste', (e) => {
    const item = [...(e.clipboardData?.items || [])].find((i) => i.type && i.type.startsWith('image/'));
    if (item) { const f = item.getAsFile(); if (f) { e.preventDefault(); uploadRoomFile(f); } }
  });
  $('dm-send-input')?.addEventListener('paste', (e) => {
    const item = [...(e.clipboardData?.items || [])].find((i) => i.type && i.type.startsWith('image/'));
    if (item) { const f = item.getAsFile(); if (f) { e.preventDefault(); uploadDmFile(f); } }
  });

  // v0.63.0: Continue Watching strip click handler
  $('continue-watching-wrap')?.addEventListener('click', (e) => {
    const card = e.target.closest('.continue-card');
    if (!card || state.creatingRoom) return;
    const url = card.dataset.cwUrl || '';
    const prov = card.dataset.cwProvider || 'web';
    const resumeS = Math.max(0, Number(card.dataset.cwResume || 0));
    if (!url) return;
    state.creatingRoom = true;
    state.pendingResumeSeek = resumeS >= 5 ? { key: canonicalResumeKey(url), posMs: resumeS * 1000, setAt: Date.now() } : null;
    showToast(resumeS >= 5 ? `Продолжаем с ${fmtTime(resumeS)}…` : 'Создаём комнату…', 'info');
    if (parseYouTubeId(url)) send({ cmd: 'create_youtube_room', url });
    else send({ cmd: 'create_provider_room', provider: prov, url });
  });

  // v0.63.0: Rave-style startup update modal (Skip / Later / Install) + auto check on launch
  $('btn-upd-later')?.addEventListener('click', () => $('update-modal')?.classList.add('hidden'));
  $('btn-upd-skip')?.addEventListener('click', () => {
    const tag = state.pendingUpdate?.latestTag || '';
    if (tag) { try { localStorage.setItem('rave_skipped_update', tag); } catch {} }
    $('update-modal')?.classList.add('hidden');
    showToast(`Обновление ${tag} пропущено`, 'info');
  });
  $('btn-upd-install')?.addEventListener('click', () => {
    const upd = state.pendingUpdate;
    if (!upd) return;
    if (upd.downloadUrl) {
      const inst = $('btn-upd-install');
      inst.disabled = true; inst.textContent = 'Загрузка…';
      const st = $('upd-modal-status');
      if (st) { st.textContent = 'Скачиваем установщик…'; st.classList.remove('hidden'); }
      send({ cmd: 'download_update', url: upd.downloadUrl });
    } else if (upd.url) {
      send({ cmd: 'open_external', url: upd.url });
      $('update-modal')?.classList.add('hidden');
    }
  });
  setTimeout(() => { send({ cmd: 'check_updates', silent: true }); }, 2500);

  // v0.64.0: My Profile button + ProfileView gallery lightbox & video launch
  $('btn-pop-profile')?.addEventListener('click', () => {
    $('popover-profile')?.classList.add('hidden');
    $('btn-profile')?.setAttribute('aria-expanded', 'false');
    const uid = state.auth?.session?.userId;
    const nm = state.auth?.session?.name || state.auth?.session?.displayName || state.auth?.session?.handle || 'Профиль';
    if (uid) openUserProfile(uid, nm, state.auth?.session?.avatar || '');
  });
  $('upm-video-tabs')?.addEventListener('click', (e) => {
    const tab = e.target.closest('[data-pv-tab]');
    if (tab) pvRenderVideosTab(tab.dataset.pvTab);
  });
  $('upm-now-card')?.addEventListener('click', (e) => {
    const btn = e.target.closest('[data-join-mesh]');
    if (!btn) return;
    const id = btn.dataset.joinMesh;
    closeUserProfile();
    if (id) send({ cmd: 'join_mesh', id });
  });
  $('btn-upm-edit-bio')?.addEventListener('click', () => {
    $('upm-bio-editor')?.classList.toggle('hidden');
    $('upm-bio-input')?.focus();
  });
  $('btn-upm-bio-cancel')?.addEventListener('click', () => {
    $('upm-bio-editor')?.classList.add('hidden');
  });
  $('btn-upm-bio-save')?.addEventListener('click', () => {
    const bio = $('upm-bio-input')?.value.trim() || '';
    send({ cmd: 'update_bio', bio });
    $('upm-bio').textContent = bio || 'Нет описания профиля';
    $('upm-bio-editor')?.classList.add('hidden');
  });
  $('upm-privacy-grid')?.addEventListener('change', (e) => {
    const sel = e.target.closest('[data-priv-sec]');
    if (!sel) return;
    send({ cmd: 'update_profile_privacy', section: sel.dataset.privSec, privacy: sel.value });
  });
  $('upm-gallery')?.addEventListener('click', (e) => {
    const img = e.target.closest('[data-lightbox-url]');
    if (img) openLightbox(img.dataset.lightboxUrl);
  });
  $('upm-videos')?.addEventListener('click', (e) => {
    const row = e.target.closest('[data-pv-url]');
    if (!row || !row.dataset.pvUrl || state.creatingRoom) return;
    const url = row.dataset.pvUrl;
    const prov = row.dataset.pvProv || 'web';
    closeUserProfile();
    state.creatingRoom = true;
    showToast('Открываем видео в комнате…', 'info');
    if (parseYouTubeId(url)) send({ cmd: 'create_youtube_room', url });
    else send({ cmd: 'create_provider_room', provider: prov, url });
  });
  // v0.69.0: Audio input/output device pickers + live microphone level test
  let micTestStream = null;
  let micTestCtx = null;
  let micTestRaf = 0;
  function stopMicTest() {
    if (micTestRaf) { cancelAnimationFrame(micTestRaf); micTestRaf = 0; }
    if (micTestStream) { micTestStream.getTracks().forEach((t) => t.stop()); micTestStream = null; }
    if (micTestCtx) { try { micTestCtx.close(); } catch {} micTestCtx = null; }
    const fill = $('mic-test-fill');
    if (fill) fill.style.width = '0%';
    const btn = $('btn-mic-test');
    if (btn) btn.textContent = 'Тест';
  }
  async function populateAudioDevices() {
    if (!navigator.mediaDevices?.enumerateDevices) return;
    try {
      const devs = await navigator.mediaDevices.enumerateDevices();
      const inSel = $('sel-audio-in');
      const outSel = $('sel-audio-out');
      const savedIn = localStorage.getItem('rave_audio_in') || '';
      const savedOut = localStorage.getItem('rave_audio_out') || '';
      if (inSel) {
        const mics = devs.filter((d) => d.kind === 'audioinput');
        inSel.innerHTML = '<option value="">По умолчанию</option>' + mics.map((d, i) =>
          `<option value="${esc(d.deviceId)}"${d.deviceId === savedIn ? ' selected' : ''}>${esc(d.label || `Микрофон ${i + 1}`)}</option>`
        ).join('');
      }
      if (outSel) {
        const spks = devs.filter((d) => d.kind === 'audiooutput');
        outSel.innerHTML = '<option value="">По умолчанию</option>' + spks.map((d, i) =>
          `<option value="${esc(d.deviceId)}"${d.deviceId === savedOut ? ' selected' : ''}>${esc(d.label || `Динамики ${i + 1}`)}</option>`
        ).join('');
      }
    } catch {}
  }
  $('sel-audio-in')?.addEventListener('change', (e) => {
    try { localStorage.setItem('rave_audio_in', e.target.value || ''); } catch {}
    showToast('Микрофон сохранён', 'ok');
  });
  $('sel-audio-out')?.addEventListener('change', (e) => {
    const id = e.target.value || '';
    try { localStorage.setItem('rave_audio_out', id); } catch {}
    document.querySelectorAll('#rtc-audio-bin audio').forEach((el) => {
      if (typeof el.setSinkId === 'function') el.setSinkId(id).catch(() => {});
    });
    showToast('Устройство вывода обновлено', 'ok');
  });
  $('btn-audio-refresh')?.addEventListener('click', populateAudioDevices);
  $('btn-mic-test')?.addEventListener('click', async () => {
    if (micTestStream) { stopMicTest(); return; }
    try {
      const micId = localStorage.getItem('rave_audio_in') || '';
      const cons = { noiseSuppression: true, echoCancellation: true, autoGainControl: true };
      if (micId) cons.deviceId = { ideal: micId };
      micTestStream = await navigator.mediaDevices.getUserMedia({ audio: cons });
      populateAudioDevices();
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) { showToast('AudioContext недоступен', 'err'); stopMicTest(); return; }
      micTestCtx = new AC();
      const src = micTestCtx.createMediaStreamSource(micTestStream);
      const analyser = micTestCtx.createAnalyser();
      analyser.fftSize = 256;
      src.connect(analyser);
      const buf = new Uint8Array(analyser.frequencyBinCount);
      $('btn-mic-test').textContent = 'Стоп';
      const tick = () => {
        if (!micTestStream) return;
        analyser.getByteFrequencyData(buf);
        let sum = 0;
        for (let i = 0; i < buf.length; i += 1) sum += buf[i];
        const pct = Math.min(100, Math.round((sum / buf.length / 110) * 100));
        if ($('mic-test-fill')) $('mic-test-fill').style.width = `${pct}%`;
        micTestRaf = requestAnimationFrame(tick);
      };
      tick();
    } catch {
      stopMicTest();
      showToast('Нет доступа к микрофону', 'err');
    }
  });
  function sendNativeNotify(title, body) {
    try {
      if (localStorage.getItem('rave_native_notify') === '0') return;
    } catch {}
    send({ cmd: 'notify_tray', title: String(title || 'Rave-Rust').slice(0, 64), body: String(body || '').slice(0, 180) });
  }
  const notifyChk = $('chk-native-notify');
  if (notifyChk) {
    try { notifyChk.checked = localStorage.getItem('rave_native_notify') !== '0'; } catch {}
    notifyChk.addEventListener('change', () => {
      try { localStorage.setItem('rave_native_notify', notifyChk.checked ? '1' : '0'); } catch {}
      showToast(notifyChk.checked ? 'Уведомления Windows включены' : 'Уведомления Windows выключены', 'ok');
    });
  }
  // v0.70.0: In-memory profile cache (60s TTL) for instant reopen
  const profileCache = new Map();
  function cacheProfileData(uid, data) {
    if (!uid || !data) return;
    profileCache.set(Number(uid), { at: Date.now(), data });
    if (profileCache.size > 32) {
      const oldest = profileCache.keys().next().value;
      profileCache.delete(oldest);
    }
  }
  $('btn-upm-bio-save')?.addEventListener('click', () => {
    const uid = Number(state.viewingProfileUid);
    if (uid) profileCache.delete(uid);
  });
  $('upm-privacy-grid')?.addEventListener('change', () => {
    const uid = Number(state.viewingProfileUid);
    if (uid) profileCache.delete(uid);
  });
  populateAudioDevices();
  $('btn-settings-close')?.addEventListener('click', stopMicTest);
})();
