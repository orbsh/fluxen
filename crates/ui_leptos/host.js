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

// Load the wasm once per page and mount one region. `options` is mount()'s vocabulary plus an
// optional top-level `upload` adapter; hooks.upload and options.upload are mutually exclusive.
export async function mountFluxen(target, options = {}) {
    if (!booting) booting = init({ module_or_path: WASM_URL });
    await booting;
    const element = typeof target === "string" ? document.querySelector(target) : target;
    if (!element) {
        throw new Error(`fluxen: mountFluxen: element ${JSON.stringify(target)} not found`);
    }
    const { upload: config, hooks = {}, ...rest } = options || {};
    if (config && hooks.upload) {
        throw new Error("fluxen: give either options.upload or options.hooks.upload, not both");
    }
    const merged = { ...hooks };
    if (config) merged.upload = buildUpload(config);
    // Handshake and ping are host concerns: the host reads the renderer's protocol version
    // from the wasm module and hands it to the host's own optional hooks (ADR 0084).
    const context = { fluxenVersion: protocol_version() };
    for (const name of ["handshake", "ping"]) {
        const hook = hooks[name];
        if (typeof hook === "function") {
            merged[name] = function (_connectionContext) {
                return hook.call(this, { ...context });
            };
        }
    }
    const opts = { ...rest };
    if (Object.keys(merged).length) opts.hooks = merged;
    return wasmMount(element, opts);
}
