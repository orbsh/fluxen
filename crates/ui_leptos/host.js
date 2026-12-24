// The fluxen JS host (ADR 0074): mounts the renderer and provides the default upload adapters.
// Zero dependencies, plain ESM, shipped beside the hashed wasm in a release. Consumers import
// this file and pass their endpoint / signer configuration; anything unusual stays a
// `hooks.upload` function (which this module passes straight through).

import init, { mount as wasmMount, protocol_version } from "./__FLUXEN_GLUE__";

const WASM_URL = new URL("./__FLUXEN_WASM__", import.meta.url).href;
let booting;

function resolve(value, file) {
    return typeof value === "function" ? value(file) : value;
}

function hasHeader(headers, name) {
    const lower = name.toLowerCase();
    return Object.keys(headers || {}).some((k) => k.toLowerCase() === lower);
}

function parseBody(xhr) {
    const text = xhr.responseText || "";
    if (!text) return null;
    try {
        return JSON.parse(text);
    } catch {
        return text;
    }
}

function parseText(text) {
    if (!text) return null;
    try {
        return JSON.parse(text);
    } catch {
        return text;
    }
}

function setHeaders(xhr, headers) {
    for (const [name, value] of Object.entries(headers || {})) {
        if (value !== undefined && value !== null) xhr.setRequestHeader(name, String(value));
    }
}

function xhrUpload({ method, url, headers, credentials, body, signal, onProgress }) {
    return new Promise((resolve, reject) => {
        if (signal && signal.aborted) {
            reject(new Error("upload aborted"));
            return;
        }
        const xhr = new XMLHttpRequest();
        xhr.open(method, url, true);
        if (credentials === "include") xhr.withCredentials = true;
        setHeaders(xhr, headers);
        if (signal) {
            signal.addEventListener("abort", () => xhr.abort(), { once: true });
        }
        if (onProgress && xhr.upload) {
            xhr.upload.onprogress = (event) => {
                onProgress(event.loaded, event.lengthComputable ? event.total : 0);
            };
        }
        xhr.onload = () => {
            if (xhr.status >= 200 && xhr.status < 300) {
                resolve({ status: xhr.status, body: parseBody(xhr), text: xhr.responseText || "" });
            } else {
                const tail = (xhr.responseText || "").slice(0, 200);
                reject(new Error(`upload failed: HTTP ${xhr.status}${tail ? " " + tail : ""}`));
            }
        };
        xhr.onerror = () => reject(new Error("upload failed: network error"));
        xhr.onabort = () => reject(new Error("upload aborted"));
        xhr.send(body);
    });
}

async function requestJson({ url, method = "POST", headers, credentials, body, signal }) {
    const response = await fetch(url, { method, headers, credentials, body, signal });
    const text = await response.text();
    const data = parseText(text);
    if (!response.ok) {
        const tail = text.slice(0, 200);
        throw new Error(`sign request failed: HTTP ${response.status}${tail ? " " + tail : ""}`);
    }
    return data;
}

// POST multipart/form-data to an ordinary web-framework endpoint.
function multipart(options = {}) {
    const {
        url,
        field = "file",
        method = "POST",
        headers,
        credentials,
        fields,
        value,
    } = options;
    return async (file, call = {}) => {
        const target = resolve(url, file);
        if (!target) throw new Error("upload.multipart: url is required");
        const form = new FormData();
        const extra = resolve(fields, file) || {};
        for (const [name, val] of Object.entries(extra)) {
            form.append(name, resolve(val, file));
        }
        form.append(field, file, file.name);
        const h = { ...(resolve(headers, file) || {}) };
        const result = await xhrUpload({
            method,
            url: target,
            headers: h,
            credentials,
            body: form,
            signal: call.signal,
            onProgress: call.onProgress,
        });
        return value ? value(result.body, file) : result.body;
    };
}

// PUT the raw file bytes (the curl -T shape).
function raw(options = {}) {
    const { url, method = "PUT", headers, credentials, value } = options;
    return async (file, call = {}) => {
        const target = resolve(url, file);
        if (!target) throw new Error("upload.raw: url is required");
        const h = { ...(resolve(headers, file) || {}) };
        if (file.type && !hasHeader(h, "content-type")) h["Content-Type"] = file.type;
        const result = await xhrUpload({
            method,
            url: target,
            headers: h,
            credentials,
            body: file,
            signal: call.signal,
            onProgress: call.onProgress,
        });
        return value ? value(result.body, file) : result.body;
    };
}

// Ask the signer for a one-time URL (S3 presigned PUT or an app's own issue-then-PUT endpoint),
// then upload the raw bytes to it. `value(issued, response, file)` maps the pair to the field value.
function presigned(options = {}) {
    const {
        sign,
        uploadMethod = "PUT",
        headers,
        credentials,
        value,
    } = options;
    if (!sign) {
        return async () => {
            throw new Error("upload.presigned: sign config or function is required");
        };
    }
    return async (file, call = {}) => {
        let issued;
        if (typeof sign === "function") {
            issued = await sign(file, call);
        } else {
            const signUrl = resolve(sign.url, file);
            if (!signUrl) throw new Error("upload.presigned: sign.url is required");
            const rawBody = sign.body ? resolve(sign.body, file) : {
                name: file.name,
                size: file.size,
                type: file.type,
            };
            const plain = rawBody !== null
                && typeof rawBody === "object"
                && !(rawBody instanceof FormData)
                && !(rawBody instanceof Blob);
            const signHeaders = { ...(resolve(sign.headers, file) || {}) };
            if (plain && !hasHeader(signHeaders, "content-type")) {
                signHeaders["Content-Type"] = "application/json";
            }
            issued = await requestJson({
                url: signUrl,
                method: sign.method || "POST",
                headers: signHeaders,
                credentials: sign.credentials ?? credentials,
                body: plain ? JSON.stringify(rawBody) : rawBody,
                signal: call.signal,
            });
        }
        if (!issued || !issued.url) throw new Error("upload.presigned: signer returned no url");
        const method = issued.method || uploadMethod;
        const h = { ...(resolve(headers, file) || {}), ...(issued.headers || {}) };
        if (file.type && !hasHeader(h, "content-type")) h["Content-Type"] = file.type;
        const result = await xhrUpload({
            method,
            url: issued.url,
            headers: h,
            credentials: issued.credentials ?? credentials,
            body: file,
            signal: call.signal,
            onProgress: call.onProgress,
        });
        if (value) return value(issued, result.body, file);
        return issued.key !== undefined ? { key: issued.key } : result.body;
    };
}

// Several upload destinations on one page: pick by the upload node's `id`, else the default.
function route(options = {}) {
    const { default: fallback, byId = {} } = options;
    return (file, call = {}) => {
        const picked = (call.id && byId[call.id]) || fallback;
        if (!picked) {
            throw new Error(`upload.route: no destination for upload node ${JSON.stringify(call.id)}`);
        }
        const adapter = typeof picked === "function" ? picked : buildUpload(picked);
        return adapter(file, call);
    };
}

function buildUpload(config) {
    if (typeof config === "function") return config;
    throw new Error("fluxen: options.upload must be an adapter function (upload.multipart/raw/presigned/route)");
}

export const upload = { multipart, raw, presigned, route };

function wsUrl(options) {
    const scheme = location.protocol === "https:" ? "wss" : "ws";
    const host = options.host || location.host;
    const path = options.path || "/channel";
    const codec = String(options.codec || "acc").trim().toLowerCase();
    if (codec !== "acc" && codec !== "json") {
        throw new Error(`fluxen: codec ${JSON.stringify(options.codec)} is neither json nor acc`);
    }
    const query = new URLSearchParams();
    query.set("codec", codec);
    for (const [key, value] of Object.entries(options.query || {})) {
        query.append(key, String(value));
    }
    return { url: `${scheme}://${host}${path}?${query}`, codec };
}

// The JS session layer: owns the WebSocket, reconnect/dead-window policy, and the host's own
// handshake/ping hooks. Fluxen only sees the byte stream (custom transport hook).
function sessionTransport(url, codec, policy, hooks, context) {
    let socket = null;
    let sink = null;
    let ready = false;
    let closed = false;
    let handle = null;
    let openedForHandle = false;
    const backlog = [];
    let retryTimer = null;
    let pingTimer = null;
    let deadTimer = null;
    let retry = policy.retryBase;
    let lastIn = Date.now();

    const retryPolicy = policy.retry;
    const retryEnabled = retryPolicy !== false;

    function sendRaw(payload) {
        if (!ready || !socket || socket.readyState !== WebSocket.OPEN) return false;
        if (typeof payload === "string") {
            socket.send(payload);
            return true;
        }
        socket.send(payload);
        return true;
    }

    function sendBusiness(bytes) {
        if (codec === "json") return sendRaw(new TextDecoder().decode(bytes));
        return sendRaw(bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes));
    }

    function flush() {
        while (backlog.length) {
            if (!sendBusiness(backlog[0])) return;
            backlog.shift();
        }
    }

    function stopTimers() {
        if (pingTimer !== null) { clearInterval(pingTimer); pingTimer = null; }
        if (deadTimer !== null) { clearInterval(deadTimer); deadTimer = null; }
    }

    function onOpen() {
        ready = true;
        retry = retryPolicy.base || 500;
        lastIn = Date.now();
        // Session handshake: the host's own hook returns a binary payload; empty means send nothing.
        if (typeof hooks.handshake === "function") {
            const payload = hooks.handshake({ ...context });
            if (payload) {
                const bytes = payload instanceof Uint8Array
                    ? payload
                    : new TextEncoder().encode(String(payload));
                if (bytes.length) socket.send(bytes);
            }
        }
        flush();
        if (handle && !openedForHandle) {
            openedForHandle = true;
            if (typeof hooks.open === "function") hooks.open(handle);
        }
        if (typeof hooks.ping === "function") {
            pingTimer = setInterval(() => {
                if (!ready || !socket || socket.readyState !== WebSocket.OPEN) return;
                const payload = hooks.ping({ ...context });
                if (!payload) return;
                const bytes = payload instanceof Uint8Array
                    ? payload
                    : new TextEncoder().encode(String(payload));
                if (bytes.length) socket.send(bytes);
            }, policy.pingMs);
        }
        if (policy.dead > 0) {
            deadTimer = setInterval(() => {
                if (!ready) return;
                if (Date.now() - lastIn >= policy.dead) {
                    if (socket) socket.close();
                }
            }, Math.max(250, Math.floor(policy.dead / 2)));
        }
    }

    function onClosed() {
        ready = false;
        openedForHandle = false;
        stopTimers();
        if (typeof hooks.close === "function") hooks.close();
        if (closed || !retryEnabled) return;
        const delay = Math.min(retry, retryPolicy.max || 10000);
        const cut = Math.floor(delay * (retryPolicy.jitter || 0) / 100 * Math.random());
        retry = Math.min(delay * 2, retryPolicy.max || 10000);
        retryTimer = setTimeout(() => { retryTimer = null; connect(); }, Math.max(1, delay - cut));
    }

    function connect() {
        if (closed) return;
        try {
            socket = new WebSocket(url);
        } catch {
            onClosed();
            return;
        }
        socket.binaryType = "arraybuffer";
        socket.addEventListener("open", onOpen);
        socket.addEventListener("message", (event) => {
            lastIn = Date.now();
            if (!sink) return;
            const data = event.data;
            if (typeof data === "string") {
                sink(new TextEncoder().encode(data));
            } else if (data instanceof ArrayBuffer) {
                sink(new Uint8Array(data));
            } else if (data instanceof Blob) {
                data.arrayBuffer().then((buf) => sink(new Uint8Array(buf))).catch(() => {});
            }
        });
        socket.addEventListener("close", onClosed);
        socket.addEventListener("error", () => {});
    }

    return {
        emit(bytes) {
            const data = new Uint8Array(bytes);
            if (ready && socket && socket.readyState === WebSocket.OPEN) {
                sendBusiness(data);
            } else if (backlog.length < 256) {
                backlog.push(data);
            }
        },
        subscribe(push) {
            sink = push;
            connect();
        },
        attach(h) {
            handle = h;
            if (ready && handle && !openedForHandle && typeof hooks.open === "function") {
                openedForHandle = true;
                hooks.open(handle);
            }
        },
        close() {
            closed = true;
            stopTimers();
            if (retryTimer !== null) clearTimeout(retryTimer);
            if (socket) socket.close();
        },
    };
}

function policyOf(options) {
    const raw = options.policy || {};
    const retry = raw.retry === false ? false : (raw.retry && typeof raw.retry === "object" ? raw.retry : {});
    if (retry === false) {
        return { dead: raw.dead || 0, retry: false, retryBase: 500, pingMs: 5000 };
    }
    if (raw.dead !== undefined && raw.dead !== 0 && !(raw.dead > 0)) {
        throw new Error("fluxen: opts.policy: dead must be > 0 (0 means off)");
    }
    return {
        dead: raw.dead || 0,
        retry: {
            base: retry.base || 500,
            max: retry.max || 10000,
            jitter: retry.jitter === undefined ? 20 : retry.jitter,
        },
        retryBase: retry.base || 500,
        pingMs: 5000,
    };
}

// Resolve the `templates` mount option (ADR 0102): one URL or a list of URLs. Each response is
// JSON — a template definition (`{name, params?, data}`), an array of them, or `{templates: [...]}`.
// Loading happens before the host session/mount exists, so no frame can be consumed before the
// definitions are registered into Ctx; a fetch/parse/shape error rejects the mount loudly.
async function loadTemplates(spec) {
    if (spec === undefined || spec === null) return undefined;
    const urls = Array.isArray(spec) ? spec : [spec];
    const defs = [];
    for (const value of urls) {
        if (typeof value !== "string" || !value.trim()) {
            throw new Error("fluxen: templates must be a URL string or an array of URL strings");
        }
        let response;
        try {
            response = await fetch(value);
        } catch (error) {
            throw new Error(`fluxen: templates ${JSON.stringify(value)} fetch failed: ${error && error.message ? error.message : error}`);
        }
        if (!response.ok) {
            throw new Error(`fluxen: templates ${JSON.stringify(value)} failed: HTTP ${response.status}`);
        }
        let body;
        try {
            body = await response.json();
        } catch (error) {
            throw new Error(`fluxen: templates ${JSON.stringify(value)} is not JSON: ${error && error.message ? error.message : error}`);
        }
        let list;
        if (Array.isArray(body)) list = body;
        else if (body && typeof body === "object" && Array.isArray(body.templates)) list = body.templates;
        else if (body && typeof body === "object" && typeof body.name === "string") list = [body];
        else {
            throw new Error(`fluxen: templates ${JSON.stringify(value)} must be a template definition, an array, or {templates: [...]}`);
        }
        for (const def of list) {
            if (!def || typeof def !== "object" || typeof def.name !== "string" || !def.name.trim()
                || !def.data || typeof def.data !== "object") {
                throw new Error(`fluxen: templates ${JSON.stringify(value)} has a definition without name/data`);
            }
            defs.push(def);
        }
    }
    return defs;
}

// Load the wasm once per page and mount one region. `options` is mount()'s vocabulary plus an
// optional top-level `upload` adapter; hooks.upload and options.upload are mutually exclusive.
export async function mountFluxen(target, options = {}) {
    if (!booting) booting = init({ module_or_path: WASM_URL });
    await booting;
    const element = typeof target === "string" ? document.querySelector(target) : target;
    if (!element) {
        throw new Error(`fluxen: mountFluxen: element ${JSON.stringify(target)} not found`);
    }
    const { upload: config, hooks = {}, policy, transport: givenTransport, templates, ...rest } = options || {};
    if (config && hooks.upload) {
        throw new Error("fluxen: give either options.upload or options.hooks.upload, not both");
    }
    const merged = { ...hooks };
    if (config) merged.upload = buildUpload(config);
    // Resolve templates before creating the session transport: a URL definition is registered
    // into Ctx before the first page frame is consumed (ADR 0102).
    const loadedTemplates = await loadTemplates(templates);
    // The renderer only receives renderer facts: codec, option slot, templates, hooks and the transport hook.
    const opts = {};
    if (rest.codec !== undefined) opts.codec = rest.codec;
    if (rest.config !== undefined) opts.config = rest.config;
    if (loadedTemplates !== undefined) opts.templates = loadedTemplates;
    if (Object.keys(merged).length) opts.hooks = merged;

    let session = null;
    if (givenTransport) {
        opts.transport = givenTransport;
    } else if (typeof window !== "undefined" && window.fluxenTransport) {
        // window.fluxenTransport is read by wasm's hook::from_window
    } else {
        const { url, codec } = wsUrl(rest);
        const resolved = policyOf({ policy });
        session = sessionTransport(url, codec, resolved, hooks, { fluxenVersion: protocol_version() });
        opts.transport = session;
    }
    const handle = await wasmMount(element, opts);
    if (session) session.attach(handle);
    return handle;
}
