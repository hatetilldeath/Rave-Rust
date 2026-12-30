export interface Env {
  ASSETS: { fetch(request: Request): Promise<Response> };
  RAVE_HMAC_SECRET?: string;
  MOJO_API_KEY?: string;
}

const API_BASES = [
  "https://api.red.wemesh.ca",
  "https://api1.a-l-p-a.com",
];
const PARSE_BASES = [
  "https://api.soborol.com/",
  "https://api5.a-l-p-a.com/",
];
const MOJO_BASES = [
  "https://api.mojoauth.com/",
  "https://auth.a-l-p-a.com/",
];
const PARSE_APP_ID = "83a03c48-0f97-4f01-8a80-f603ea2a2270";
const PARSE_CLIENT_VERSION = "js3.4.1";
const MOJO_REDIRECT_URL = "https://rave.watch/mojoauth";

const CLIENT_VERSION = "1.19.1.2.0";
const WEMESH_PLATFORM = "Desktop";
const WEMESH_API_VERSION = "5.0";
const CHALLENGE_SUPPORT = "web/1";

const ALLOWED_WS_SUFFIXES = [
  ".wemesh.ca",
  ".rave.io",
  ".hilljam.com",
  ".a-l-p-a.com",
];

const ALLOWED_API_PREFIXES = [
  "meshes/",
  "friendships",
  "profiles/",
  "desktop/session/",
  "users/self/",
  "history",
  "auth2/",
  "parse/",
];

function resolveAllowedOrigin(origin: string | null): string {
  if (!origin) return "https://rave-web.rave-web.workers.dev";
  try {
    const u = new URL(origin);
    const h = u.hostname.toLowerCase();
    if (
      h === "rave-web.rave-web.workers.dev" ||
      h === "localhost" ||
      h === "127.0.0.1"
    ) {
      return u.origin;
    }
  } catch { /* noop */ }
  return "https://rave-web.rave-web.workers.dev";
}

function corsHeaders(origin: string | null): Record<string, string> {
  return {
    "Access-Control-Allow-Origin": resolveAllowedOrigin(origin),
    "Access-Control-Allow-Methods": "GET,POST,PUT,PATCH,DELETE,OPTIONS",
    "Access-Control-Allow-Headers": "Content-Type,Authorization,X-Rave-SSAID",
    "Access-Control-Max-Age": "86400",
    Vary: "Origin",
  };
}

function jsonResponse(data: unknown, status: number, origin: string | null): Response {
  return new Response(JSON.stringify(data), {
    status,
    headers: {
      "Content-Type": "application/json; charset=utf-8",
      ...corsHeaders(origin),
    },
  });
}

function arrayBufferToBase64(buf: ArrayBuffer): string {
  const bytes = new Uint8Array(buf);
  let bin = "";
  for (let i = 0; i < bytes.length; i += 1) {
    bin += String.fromCharCode(bytes[i]);
  }
  return btoa(bin);
}

async function signRequestHash(
  secret: string,
  tsMs: number,
  token: string,
  bodyLen: number
): Promise<string> {
  const enc = new TextEncoder();
  const key = await crypto.subtle.importKey(
    "raw",
    enc.encode(secret),
    { name: "HMAC", hash: "SHA-256" },
    false,
    ["sign"]
  );
  const sig = await crypto.subtle.sign(
    "HMAC",
    key,
    enc.encode(`${tsMs}:${token || "null"}:${bodyLen}`)
  );
  return arrayBufferToBase64(sig);
}

function isAllowedWsHost(host: string): boolean {
  const h = host.trim().toLowerCase();
  if (!h || h.startsWith(".") || /[/?#@:\s\\]/.test(h) || h.includes("..")) return false;
  try {
    const parsed = new URL(`https://${h}`);
    if (parsed.hostname !== h || parsed.port) return false;
    return ALLOWED_WS_SUFFIXES.some((s) => h.endsWith(s));
  } catch {
    return false;
  }
}

function isAllowedRavePath(rawSubPath: string): boolean {
  if (!rawSubPath || rawSubPath.startsWith("/")) return false;
  let decoded = rawSubPath;
  try { decoded = decodeURIComponent(rawSubPath); } catch { return false; }
  if (
    !decoded ||
    decoded.startsWith("/") ||
    decoded.includes("..") ||
    decoded.includes("\\") ||
    /[\s\x00-\x1f]/.test(decoded)
  ) {
    return false;
  }
  return ALLOWED_API_PREFIXES.some((p) => decoded === p.replace(/\/$/, "") || decoded.startsWith(p));
}

async function proxyRaveApi(
  request: Request,
  env: Env,
  subPath: string,
  search: string
): Promise<Response> {
  const origin = request.headers.get("Origin");
  if (!env.RAVE_HMAC_SECRET) {
    return jsonResponse(
      { error: "RAVE_HMAC_SECRET is not configured on this Worker." },
      500,
      origin
    );
  }
  if (!isAllowedRavePath(subPath)) {
    return jsonResponse({ error: "Invalid or disallowed API path" }, 400, origin);
  }

  const rawAuth = request.headers.get("Authorization") || "";
  const token = rawAuth.replace(/^bearer\s+/i, "").replace(/^r:/i, "").trim();
  const ssaid = (request.headers.get("X-Rave-SSAID") || "").trim() || "web-device";
  const hasBody = !["GET", "HEAD"].includes(request.method.toUpperCase());
  const bodyBuf = hasBody ? await request.arrayBuffer() : new ArrayBuffer(0);
  const ts = Date.now();
  const requestHash = await signRequestHash(
    env.RAVE_HMAC_SECRET,
    ts,
    token,
    bodyBuf.byteLength
  );

  const fwdHeaders = new Headers();
  if (hasBody) {
    fwdHeaders.set("Content-Type", request.headers.get("Content-Type") || "application/json");
  }
  fwdHeaders.set("WeMesh-Platform", WEMESH_PLATFORM);
  fwdHeaders.set("Client-Version", CLIENT_VERSION);
  fwdHeaders.set("Wemesh-Api-Version", WEMESH_API_VERSION);
  fwdHeaders.set("X-Challenge-Support", CHALLENGE_SUPPORT);
  fwdHeaders.set("request-ts", String(ts));
  fwdHeaders.set("ssaid", ssaid);
  fwdHeaders.set("request-hash", requestHash);
  if (token) {
    fwdHeaders.set("authorization", `bearer ${token}`);
  }

  let lastResp: Response | null = null;
  for (const base of API_BASES) {
    const target = `${base}/${subPath}${search}`;
    try {
      const resp = await fetch(target, {
        method: request.method,
        headers: fwdHeaders,
        body: hasBody ? bodyBuf : undefined,
      });
      lastResp = resp;
      if (resp.status < 500) break;
    } catch {
      // Try secondary API base
    }
  }

  if (!lastResp) {
    return jsonResponse({ error: "Upstream Rave API unreachable" }, 502, origin);
  }

  const outHeaders = new Headers();
  const ct = lastResp.headers.get("Content-Type");
  if (ct) outHeaders.set("Content-Type", ct);
  for (const [k, v] of Object.entries(corsHeaders(origin))) {
    outHeaders.set(k, v);
  }
  return new Response(lastResp.body, {
    status: lastResp.status,
    headers: outHeaders,
  });
}

async function handleYtSearch(url: URL, origin: string | null): Promise<Response> {
  const q = (url.searchParams.get("q") || "").trim();
  if (q.length < 2) return jsonResponse({ items: [] }, 200, origin);

  const payload = {
    context: {
      client: {
        clientName: "WEB",
        clientVersion: "2.20250101.00.00",
        hl: "ru",
        gl: "RU",
      },
    },
    query: q,
  };

  const parseYtNodes = (data: unknown) => {
    const items: Array<{ id: string; title: string; channel: string; duration: string; thumb: string; url: string }> = [];
    const seen = new Set<string>();
    const walk = (node: unknown) => {
      if (!node || typeof node !== "object" || items.length >= 12) return;
      if (Array.isArray(node)) {
        for (const el of node) walk(el);
        return;
      }
      const obj = node as Record<string, unknown>;
      const vr = obj.videoRenderer as Record<string, unknown> | undefined;
      if (vr && typeof vr.videoId === "string" && /^[a-zA-Z0-9_-]{11}$/.test(vr.videoId) && !seen.has(vr.videoId)) {
        const titleRuns = ((vr.title as Record<string, unknown>)?.runs as Array<{ text?: string }>) || [];
        const title = titleRuns.map((r) => r.text || "").join("").trim();
        const ownerRuns = ((vr.ownerText as Record<string, unknown>)?.runs as Array<{ text?: string }>) || [];
        const channel = ownerRuns.map((r) => r.text || "").join("").trim();
        const dur = ((vr.lengthText as Record<string, unknown>)?.simpleText as string) || "";
        const id = vr.videoId;
        if (title) {
          seen.add(id);
          items.push({
            id,
            title,
            channel,
            duration: dur,
            thumb: `https://i.ytimg.com/vi/${id}/hqdefault.jpg`,
            url: `https://www.youtube.com/watch?v=${id}`,
          });
        }
        return;
      }
      for (const v of Object.values(obj)) walk(v);
    };
    walk(data);
    return items;
  };

  try {
    const resp = await fetch("https://www.youtube.com/youtubei/v1/search?prettyPrint=false", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        "Origin": "https://www.youtube.com",
        "Referer": "https://www.youtube.com/",
        "Accept-Language": "ru-RU,ru;q=0.9,en;q=0.8",
        "X-YouTube-Client-Name": "1",
        "X-YouTube-Client-Version": "2.20250101.00.00",
      },
      body: JSON.stringify(payload),
    });
    if (resp.ok) {
      const data = await resp.json();
      const items = parseYtNodes(data);
      if (items.length) return jsonResponse({ items, source: "innertube" }, 200, origin);
    }
    const htmlResp = await fetch(`https://www.youtube.com/results?search_query=${encodeURIComponent(q)}&hl=ru`, {
      headers: {
        "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        "Accept-Language": "ru-RU,ru;q=0.9,en;q=0.8",
      },
    });
    if (htmlResp.ok) {
      const html = await htmlResp.text();
      const m = html.match(/var ytInitialData = (\{.+?\});<\/script>/);
      if (m) {
        const items = parseYtNodes(JSON.parse(m[1]));
        if (items.length) return jsonResponse({ items, source: "html" }, 200, origin);
      }
    }
    if (resp.ok || htmlResp.ok) {
      return jsonResponse({ items: [], source: "empty" }, 200, origin);
    }
    return jsonResponse({ items: [], error: `YouTube unavailable (innertube=${resp.status}, html=${htmlResp.status})` }, 502, origin);
  } catch (err) {
    return jsonResponse({ items: [], error: String(err) }, 502, origin);
  }
}

async function handleMercuryWs(url: URL, request: Request): Promise<Response> {
  if (request.headers.get("Upgrade") !== "websocket") {
    return new Response("Expected Upgrade: websocket", { status: 426 });
  }
  const server = (url.searchParams.get("server") || "").trim();
  const roomId = (url.searchParams.get("roomId") || "").trim();
  const peerId = (url.searchParams.get("peerId") || "").trim();
  if (!isAllowedWsHost(server) || !roomId || !peerId) {
    return new Response("Invalid Mercury parameters", { status: 400 });
  }

  const targetUrl = `https://${server}/?roomId=${encodeURIComponent(roomId)}&peerId=${encodeURIComponent(peerId)}`;
  let upstreamResp: Response;
  try {
    upstreamResp = await fetch(targetUrl, {
      headers: {
        Upgrade: "websocket",
        "Sec-WebSocket-Protocol": "protoo",
      },
    });
  } catch {
    return new Response("Upstream Mercury WS unreachable", { status: 502 });
  }
  const upstreamWs = (upstreamResp as Response & { webSocket?: WebSocket }).webSocket;
  if (upstreamResp.status !== 101 || !upstreamWs) {
    return new Response("Upstream Mercury WS failed", { status: 502 });
  }

  const pair = new (globalThis as unknown as { WebSocketPair: new () => { 0: WebSocket; 1: WebSocket } }).WebSocketPair();
  const client = pair[0];
  const workerSide = pair[1];
  (upstreamWs as WebSocket & { accept(): void }).accept();
  (workerSide as WebSocket & { accept(): void }).accept();

  const safeClose = (ws: WebSocket) => {
    try { ws.close(); } catch { /* noop */ }
  };
  workerSide.addEventListener("message", (ev) => {
    try { upstreamWs.send(ev.data); } catch { safeClose(workerSide); }
  });
  upstreamWs.addEventListener("message", (ev) => {
    try { workerSide.send(ev.data); } catch { safeClose(upstreamWs); }
  });
  workerSide.addEventListener("close", () => safeClose(upstreamWs));
  upstreamWs.addEventListener("close", () => safeClose(workerSide));
  workerSide.addEventListener("error", () => safeClose(upstreamWs));
  upstreamWs.addEventListener("error", () => safeClose(workerSide));

  return new Response(null, {
    status: 101,
    webSocket: client,
    headers: { "Sec-WebSocket-Protocol": "protoo" },
  } as ResponseInit & { webSocket: WebSocket });
}

async function gatekeeperCall(
  env: Env,
  method: string,
  subPath: string,
  token: string,
  ssaid: string,
  bodyObj?: unknown
): Promise<{ status: number; text: string; json: Record<string, unknown> | null }> {
  const bodyStr = bodyObj !== undefined ? JSON.stringify(bodyObj) : "";
  const bodyBytes = new TextEncoder().encode(bodyStr);
  const ts = Date.now();
  const requestHash = await signRequestHash(
    env.RAVE_HMAC_SECRET || "",
    ts,
    token,
    bodyBytes.byteLength
  );
  const hdrs = new Headers();
  hdrs.set("Content-Type", "application/json");
  hdrs.set("WeMesh-Platform", WEMESH_PLATFORM);
  hdrs.set("Client-Version", CLIENT_VERSION);
  hdrs.set("Wemesh-Api-Version", WEMESH_API_VERSION);
  hdrs.set("X-Challenge-Support", CHALLENGE_SUPPORT);
  hdrs.set("request-ts", String(ts));
  hdrs.set("ssaid", ssaid || "web-device");
  hdrs.set("request-hash", requestHash);
  if (token) hdrs.set("authorization", `bearer ${token}`);

  let lastResp: Response | null = null;
  for (const base of API_BASES) {
    try {
      const resp = await fetch(`${base}/${subPath}`, {
        method,
        headers: hdrs,
        body: bodyObj !== undefined ? bodyBytes : undefined,
      });
      lastResp = resp;
      if (resp.status < 500) break;
    } catch { /* try backup */ }
  }
  if (!lastResp) throw new Error("Upstream Rave API unreachable");
  const text = await lastResp.text();
  let json: Record<string, unknown> | null = null;
  try { json = JSON.parse(text) as Record<string, unknown>; } catch { /* noop */ }
  return { status: lastResp.status, text, json };
}

async function mojoCall(
  env: Env,
  method: string,
  path: string,
  bodyObj?: unknown
): Promise<{ status: number; text: string; json: Record<string, unknown> | null }> {
  if (!env.MOJO_API_KEY) throw new Error("MOJO_API_KEY is not configured on this Worker.");
  let lastResp: Response | null = null;
  for (const base of MOJO_BASES) {
    try {
      const resp = await fetch(`${base}${path.replace(/^\/+/, "")}`, {
        method,
        headers: {
          "X-API-Key": env.MOJO_API_KEY,
          "Content-Type": "application/json",
        },
        body: bodyObj !== undefined ? JSON.stringify(bodyObj) : undefined,
      });
      lastResp = resp;
      if (resp.status < 500) break;
    } catch { /* try backup */ }
  }
  if (!lastResp) throw new Error("MojoAuth unreachable");
  const text = await lastResp.text();
  let json: Record<string, unknown> | null = null;
  try { json = JSON.parse(text) as Record<string, unknown>; } catch { /* noop */ }
  return { status: lastResp.status, text, json };
}

async function parseCreateUser(bodyObj: Record<string, unknown>): Promise<Record<string, unknown>> {
  let lastErr = "Parse server unreachable";
  for (const base of PARSE_BASES) {
    try {
      const resp = await fetch(`${base}parse/users`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(bodyObj),
      });
      const text = await resp.text();
      if (resp.ok) return JSON.parse(text) as Record<string, unknown>;
      lastErr = `Parse HTTP ${resp.status}: ${text.slice(0, 180)}`;
      if (resp.status < 500) throw new Error(lastErr);
    } catch (e) {
      lastErr = String(e);
      if (lastErr.includes("Parse HTTP 4")) throw e;
    }
  }
  throw new Error(lastErr);
}

function applyLoginFields(sess: Record<string, unknown>, payload: Record<string, unknown> | null) {
  if (!payload) return;
  const root = (payload.data && typeof payload.data === "object" ? payload.data : payload) as Record<string, unknown>;
  const rawId = root.id;
  if (typeof rawId === "number" || (typeof rawId === "string" && /^\d+$/.test(rawId))) {
    sess.userId = Number(rawId);
  }
  for (const key of ["name", "handle", "email", "country"]) {
    const val = root[key];
    if (typeof val === "string" && val.trim()) sess[key] = val.trim();
  }
  const dispAv = root.displayAvatar || root.display_avatar;
  if (typeof dispAv === "string" && dispAv.trim()) {
    sess.avatar = dispAv.trim();
  } else if (root.avatars && typeof root.avatars === "object") {
    const avs = root.avatars as Record<string, unknown>;
    for (const k of ["large", "medium", "small", "original", "default"]) {
      if (typeof avs[k] === "string" && (avs[k] as string).trim()) {
        sess.avatar = (avs[k] as string).trim();
        break;
      }
    }
  } else if (typeof root.avatar === "string" && root.avatar.trim()) {
    sess.avatar = root.avatar.trim();
  }
}

async function handleMojoStart(request: Request, env: Env, origin: string | null): Promise<Response> {
  try {
    const body = (await request.json()) as { email?: string; lang?: string };
    const email = String(body.email || "").trim();
    const lang = String(body.lang || "ru").trim() || "ru";
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) {
      return jsonResponse({ error: "Введите корректный email" }, 400, origin);
    }
    const path = `users/magiclink?language=${encodeURIComponent(lang)}&redirect_url=${encodeURIComponent(MOJO_REDIRECT_URL)}`;
    const res = await mojoCall(env, "POST", path, { email });
    if (res.status < 200 || res.status >= 300) {
      return jsonResponse({ error: res.json?.message || res.text.slice(0, 180) || `MojoAuth HTTP ${res.status}` }, res.status, origin);
    }
    const stateId = String(res.json?.state_id || "");
    if (!stateId) return jsonResponse({ error: "MojoAuth не вернул state_id" }, 502, origin);
    return jsonResponse({ stateId }, 200, origin);
  } catch (err) {
    return jsonResponse({ error: String(err) }, 502, origin);
  }
}

async function handleMojoStatus(url: URL, env: Env, origin: string | null): Promise<Response> {
  const stateId = (url.searchParams.get("state_id") || "").trim();
  if (!stateId) return jsonResponse({ error: "Missing state_id" }, 400, origin);
  try {
    const res = await mojoCall(env, "GET", `users/status?state_id=${encodeURIComponent(stateId)}`);
    if (res.status < 200 || res.status >= 300) {
      return jsonResponse({ error: res.json?.message || `MojoAuth HTTP ${res.status}` }, res.status, origin);
    }
    const data = res.json || {};
    if (data.authenticated !== true) return jsonResponse({ authenticated: false }, 200, origin);
    const user = (data.user || {}) as Record<string, unknown>;
    const oauth = (data.oauth || {}) as Record<string, unknown>;
    const identifier = String(user.identifier || "");
    const idToken = String(oauth.id_token || "");
    if (!identifier || !idToken) {
      return jsonResponse({ error: "MojoAuth не вернул identifier или id_token" }, 502, origin);
    }
    const name = identifier.split("@")[0] || "Rave User";
    return jsonResponse({
      authenticated: true,
      authData: { id: identifier, id_token: idToken },
      userInfo: { name, avatar: "", email: identifier },
    }, 200, origin);
  } catch (err) {
    return jsonResponse({ error: String(err) }, 502, origin);
  }
}

async function handleAuthComplete(request: Request, env: Env, origin: string | null): Promise<Response> {
  if (!env.RAVE_HMAC_SECRET) {
    return jsonResponse({ error: "RAVE_HMAC_SECRET is not configured" }, 500, origin);
  }
  try {
    const body = (await request.json()) as {
      provider?: string;
      authData?: Record<string, unknown>;
      userInfo?: { name?: string; avatar?: string; email?: string };
      deviceId?: string;
      ssaid?: string;
      lang?: string;
    };
    const provider = String(body.provider || "").trim().toLowerCase();
    if (!["google", "facebook", "mojo"].includes(provider)) {
      return jsonResponse({ error: "Unsupported provider" }, 400, origin);
    }
    const authData = body.authData || {};
    const userInfo = body.userInfo || {};
    const deviceId = String(body.deviceId || crypto.randomUUID()).trim();
    const ssaid = String(body.ssaid || deviceId.replace(/-/g, "")).trim();
    const lang = String(body.lang || "ru").trim() || "ru";

    // Step 1: prelink (best-effort)
    try {
      await gatekeeperCall(env, "POST", `auth2/${provider}/prelink`, "", ssaid, { authData, deviceId });
    } catch { /* ignore best-effort */ }

    // Step 2: Parse social login
    const parseRes = await parseCreateUser({
      authData: { [provider]: authData },
      _ApplicationId: PARSE_APP_ID,
      _ClientVersion: PARSE_CLIENT_VERSION,
      _InstallationId: deviceId,
    });
    const parseObjectId = String(parseRes.objectId || "");
    const rawSessionToken = String(parseRes.sessionToken || "");
    if (!parseObjectId || !rawSessionToken) {
      return jsonResponse({ error: "Parse не вернул sessionToken" }, 502, origin);
    }
    const bearer = rawSessionToken.replace(/^r:/i, "");

    // Step 3: auth2/{provider}/login
    const platRes = await gatekeeperCall(env, "POST", `auth2/${provider}/login`, bearer, ssaid, {
      deviceId,
      platform: provider,
      lang,
      parseId: parseObjectId,
      parseToken: bearer,
      platId: String(authData.id || ""),
      name: String(userInfo.name || ""),
      avatar: String(userInfo.avatar || ""),
      email: String(userInfo.email || ""),
    });
    if (platRes.status >= 400) {
      return jsonResponse({ error: platRes.json?.message || platRes.text.slice(0, 200) || `auth2/${provider}/login HTTP ${platRes.status}` }, platRes.status, origin);
    }

    // Step 4: auth/login (quickLogin)
    const quickRes = await gatekeeperCall(env, "POST", "auth/login", bearer, ssaid, {
      deviceId,
      machineId: ssaid,
      lang,
    });
    if (quickRes.status >= 400) {
      return jsonResponse({ error: quickRes.json?.message || quickRes.text.slice(0, 200) || `auth/login HTTP ${quickRes.status}` }, quickRes.status, origin);
    }

    const session: Record<string, unknown> = {
      provider,
      parseObjectId,
      token: bearer,
      userId: 0,
      name: String(userInfo.name || "Rave User"),
      handle: "",
      avatar: String(userInfo.avatar || ""),
      email: String(userInfo.email || ""),
      country: "",
      deviceId,
      ssaid,
    };
    applyLoginFields(session, platRes.json);
    applyLoginFields(session, quickRes.json);
    return jsonResponse({ session }, 200, origin);
  } catch (err) {
    return jsonResponse({ error: String(err) }, 502, origin);
  }
}

async function handleRutubeSearch(url: URL, origin: string | null): Promise<Response> {
  const q = (url.searchParams.get("q") || "").trim();
  if (q.length < 2) return jsonResponse({ items: [] }, 200, origin);
  try {
    const resp = await fetch(`https://rutube.ru/api/search/video/?query=${encodeURIComponent(q)}&format=json`, {
      headers: {
        "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        "Accept": "application/json",
      },
    });
    if (!resp.ok) return jsonResponse({ items: [], error: `Rutube HTTP ${resp.status}` }, resp.status, origin);
    const data = (await resp.json()) as { results?: Array<Record<string, unknown>> };
    const fmtDur = (sec: number) => {
      if (!Number.isFinite(sec) || sec <= 0) return "";
      const s = Math.floor(sec);
      const h = Math.floor(s / 3600);
      const m = Math.floor((s % 3600) / 60);
      const r = s % 60;
      const p = (n: number) => String(n).padStart(2, "0");
      return h > 0 ? `${h}:${p(m)}:${p(r)}` : `${p(m)}:${p(r)}`;
    };
    const items = (data.results || []).slice(0, 12).map((r) => {
      const id = String(r.id || "");
      const title = String(r.title || "").trim();
      const videoUrl = String(r.video_url || (id ? `https://rutube.ru/video/${id}/` : "")).trim();
      const thumb = String(r.thumbnail_url || "").trim();
      const author = (r.author as Record<string, unknown> | undefined)?.name;
      return {
        id,
        title,
        channel: String(author || "Rutube"),
        duration: fmtDur(Number(r.duration || 0)),
        thumb,
        url: videoUrl,
        provider: "rutube",
      };
    }).filter((it) => it.title && it.url);
    return jsonResponse({ items, source: "rutube" }, 200, origin);
  } catch (err) {
    return jsonResponse({ items: [], error: String(err) }, 502, origin);
  }
}

function isSafePublicUrl(raw: string): URL | null {
  try {
    const u = new URL(raw.trim());
    if (u.protocol !== "https:" && u.protocol !== "http:") return null;
    const h = u.hostname.toLowerCase().replace(/\.+$/, "");
    if (!h || h === "localhost" || h.endsWith(".localhost") || h.endsWith(".local")) return null;
    if (h.startsWith("[") || /^[\d.]+$/.test(h) || /^0x[0-9a-f]+$/i.test(h)) return null;
    return u;
  } catch {
    return null;
  }
}

function decodeHtmlEntities(s: string): string {
  return s
    .replace(/&amp;/gi, "&")
    .replace(/&quot;/gi, "\"")
    .replace(/&#39;|&apos;/gi, "'")
    .replace(/&lt;/gi, "<")
    .replace(/&gt;/gi, ">")
    .replace(/&nbsp;/gi, " ")
    .replace(/&laquo;/gi, "«")
    .replace(/&raquo;/gi, "»")
    .replace(/&mdash;/gi, "—")
    .replace(/&ndash;/gi, "–")
    .replace(/&#x([0-9a-f]+);/gi, (_, hex) => {
      const code = parseInt(hex, 16);
      return Number.isFinite(code) && code > 0 && code < 0x110000 ? String.fromCodePoint(code) : "";
    })
    .replace(/&#(\d+);/g, (_, n) => {
      const code = Number(n);
      return Number.isFinite(code) && code > 0 && code < 0x110000 ? String.fromCodePoint(code) : "";
    })
    .replace(/\s+/g, " ")
    .trim();
}

function extractMetaTag(html: string, key: string): string {
  const re = new RegExp(
    `<meta[^>]+(?:property|name)=["']${key}["'][^>]+content=(?:"([^"]*)"|'([^']*)')|<meta[^>]+content=(?:"([^"]*)"|'([^']*)')[^>]+(?:property|name)=["']${key}["']`,
    "i"
  );
  const m = html.match(re);
  return m ? decodeHtmlEntities(m[1] || m[2] || m[3] || m[4] || "") : "";
}

async function handlePageMeta(url: URL, origin: string | null): Promise<Response> {
  const rawTarget = (url.searchParams.get("url") || "").trim();
  let curUrl = isSafePublicUrl(rawTarget);
  if (!curUrl) {
    return jsonResponse({ error: "Invalid or unsupported URL" }, 400, origin);
  }
  const ac = new AbortController();
  const timer = setTimeout(() => ac.abort(), 5000);
  try {
    let resp: Response | null = null;
    for (let hop = 0; hop < 4; hop += 1) {
      resp = await fetch(curUrl.toString(), {
        method: "GET",
        redirect: "manual",
        signal: ac.signal,
        headers: {
          "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
          "Accept": "text/html,application/xhtml+xml;q=0.9,*/*;q=0.5",
          "Accept-Language": "ru-RU,ru;q=0.9,en;q=0.8",
        },
      });
      if (resp.status >= 300 && resp.status < 400) {
        const loc = resp.headers.get("Location");
        if (!loc) break;
        const nextUrl = isSafePublicUrl(new URL(loc, curUrl).toString());
        if (!nextUrl) {
          clearTimeout(timer);
          return jsonResponse({ error: "Blocked redirect target" }, 400, origin);
        }
        curUrl = nextUrl;
        continue;
      }
      break;
    }
    clearTimeout(timer);
    if (!resp) {
      return jsonResponse({ error: "Empty upstream response" }, 502, origin);
    }
    const target = curUrl;
    const xfoTokens = (resp.headers.get("X-Frame-Options") || "")
      .toLowerCase()
      .split(",")
      .map((s) => s.trim());
    const xfoBlocked = xfoTokens.some((t) => t === "deny" || t === "sameorigin" || t.startsWith("allow-from"));
    const csp = (resp.headers.get("Content-Security-Policy") || "").trim().toLowerCase();
    const faMatch = csp.match(/frame-ancestors\s+([^;]+)/);
    const frameAncestorsBlocked = Boolean(faMatch && !/(?:^|\s)\*(?:\s|$)/.test(faMatch[1]));
    const embeddable = !(xfoBlocked || frameAncestorsBlocked);

    const rawCt = resp.headers.get("Content-Type") || "";
    const ct = rawCt.toLowerCase();
    if (!ct.includes("text/html") && !ct.includes("application/xhtml")) {
      return jsonResponse({
        url: resp.url || target.toString(),
        title: target.hostname,
        site: target.hostname,
        image: "",
        embeddable,
      }, 200, origin);
    }

    const MAX_BYTES = 196 * 1024;
    const chunks: Uint8Array[] = [];
    let totalBytes = 0;
    let tail = "";
    const reader = resp.body?.getReader();
    if (reader) {
      while (totalBytes < MAX_BYTES) {
        const chunk = await reader.read();
        if (chunk.done) break;
        chunks.push(chunk.value);
        totalBytes += chunk.value.byteLength;
        const probe = tail + new TextDecoder("latin1").decode(chunk.value);
        if (/<\/head>/i.test(probe)) break;
        tail = probe.slice(-16);
      }
      try { await reader.cancel(); } catch { /* noop */ }
    } else {
      const ab = await resp.arrayBuffer();
      const slice = new Uint8Array(ab.slice(0, MAX_BYTES));
      chunks.push(slice);
      totalBytes = slice.byteLength;
    }

    const merged = new Uint8Array(totalBytes);
    let offset = 0;
    for (const c of chunks) {
      merged.set(c, offset);
      offset += c.byteLength;
    }

    const latinHead = new TextDecoder("latin1").decode(merged);
    const ctCharset = rawCt.match(/charset=["']?([a-zA-Z0-9._-]+)/i)?.[1] || "";
    const metaCharset = latinHead.match(/<meta[^>]+charset=["']?([a-zA-Z0-9._-]+)/i)?.[1] || "";
    const pickedCharset = (ctCharset || metaCharset || "utf-8").toLowerCase();
    let html = "";
    try {
      html = new TextDecoder(pickedCharset).decode(merged);
    } catch {
      html = new TextDecoder("utf-8").decode(merged);
    }

    const ogTitle = extractMetaTag(html, "og:title") || extractMetaTag(html, "twitter:title");
    const tagTitleMatch = html.match(/<title[^>]*>([^<]{1,240})<\/title>/i);
    const title = ogTitle || (tagTitleMatch ? decodeHtmlEntities(tagTitleMatch[1]) : "") || target.hostname;
    const site = extractMetaTag(html, "og:site_name") || target.hostname.replace(/^www\./, "");
    const rawImg = extractMetaTag(html, "og:image") || extractMetaTag(html, "twitter:image");
    let image = "";
    if (rawImg) {
      try {
        const resolved = new URL(rawImg, resp.url || target.toString());
        if (resolved.protocol === "https:" || resolved.protocol === "http:") {
          image = resolved.toString();
        }
      } catch { /* noop */ }
    }

    return jsonResponse({
      url: resp.url || target.toString(),
      title: title.slice(0, 140),
      site: site.slice(0, 60),
      image,
      embeddable,
    }, 200, origin);
  } catch (err) {
    clearTimeout(timer);
    return jsonResponse({ error: String(err) }, 502, origin);
  }
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    const origin = request.headers.get("Origin");

    if (request.method === "OPTIONS") {
      return new Response(null, { status: 204, headers: corsHeaders(origin) });
    }

    if (url.pathname === "/api/health") {
      return jsonResponse({
        ok: true,
        mode: "rave-web-edge",
        signed: Boolean(env.RAVE_HMAC_SECRET),
        mojo: Boolean(env.MOJO_API_KEY),
      }, 200, origin);
    }

    if (url.pathname === "/api/auth/mojo/start" && request.method === "POST") {
      return handleMojoStart(request, env, origin);
    }
    if (url.pathname === "/api/auth/mojo/status" && request.method === "GET") {
      return handleMojoStatus(url, env, origin);
    }
    if (url.pathname === "/api/auth/complete" && request.method === "POST") {
      return handleAuthComplete(request, env, origin);
    }

    if (url.pathname === "/api/yt-search" && request.method === "GET") {
      return handleYtSearch(url, origin);
    }
    if (url.pathname === "/api/rutube-search" && request.method === "GET") {
      return handleRutubeSearch(url, origin);
    }
    if (url.pathname === "/api/page-meta" && request.method === "GET") {
      return handlePageMeta(url, origin);
    }

    if (url.pathname.startsWith("/api/rave/")) {
      const subPath = url.pathname.slice("/api/rave/".length);
      return proxyRaveApi(request, env, subPath, url.search);
    }

    if (url.pathname === "/ws/mercury") {
      return handleMercuryWs(url, request);
    }

    return env.ASSETS.fetch(request);
  },
};
