export interface Env {
  ASSETS: { fetch(request: Request): Promise<Response> };
  RAVE_HMAC_SECRET?: string;
}

const API_BASES = [
  "https://api.red.wemesh.ca",
  "https://api1.a-l-p-a.com",
];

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

function corsHeaders(origin: string | null): Record<string, string> {
  return {
    "Access-Control-Allow-Origin": origin || "*",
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
  if (!h || h.includes("/") || h.includes("@") || h.includes("..")) return false;
  return ALLOWED_WS_SUFFIXES.some((s) => h.endsWith(s));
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
  if (!subPath || subPath.includes("..") || subPath.startsWith("/")) {
    return jsonResponse({ error: "Invalid API path" }, 400, origin);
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
  fwdHeaders.set("Content-Type", request.headers.get("Content-Type") || "application/json");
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
  const upstreamResp = await fetch(targetUrl, {
    headers: {
      Upgrade: "websocket",
      "Sec-WebSocket-Protocol": "protoo",
    },
  });
  const upstreamWs = (upstreamResp as Response & { webSocket?: WebSocket }).webSocket;
  if (!upstreamWs) {
    return new Response("Upstream Mercury WS failed", { status: 502 });
  }

  const pair = new (globalThis as unknown as { WebSocketPair: new () => { 0: WebSocket; 1: WebSocket } }).WebSocketPair();
  const client = pair[0];
  const workerSide = pair[1];
  (upstreamWs as WebSocket & { accept(): void }).accept();
  (workerSide as WebSocket & { accept(): void }).accept();

  workerSide.addEventListener("message", (ev) => {
    try {
      upstreamWs.send(ev.data);
    } catch {
      try { workerSide.close(); } catch { /* noop */ }
    }
  });
  upstreamWs.addEventListener("message", (ev) => {
    try {
      workerSide.send(ev.data);
    } catch {
      try { upstreamWs.close(); } catch { /* noop */ }
    }
  });
  workerSide.addEventListener("close", () => {
    try { upstreamWs.close(); } catch { /* noop */ }
  });
  upstreamWs.addEventListener("close", () => {
    try { workerSide.close(); } catch { /* noop */ }
  });

  return new Response(null, {
    status: 101,
    webSocket: client,
    headers: { "Sec-WebSocket-Protocol": "protoo" },
  } as ResponseInit & { webSocket: WebSocket });
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    const origin = request.headers.get("Origin");

    if (request.method === "OPTIONS") {
      return new Response(null, { status: 204, headers: corsHeaders(origin) });
    }

    if (url.pathname === "/api/health") {
      return jsonResponse({ ok: true, mode: "rave-web-edge", signed: Boolean(env.RAVE_HMAC_SECRET) }, 200, origin);
    }

    if (url.pathname === "/api/yt-search" && request.method === "GET") {
      return handleYtSearch(url, origin);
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
