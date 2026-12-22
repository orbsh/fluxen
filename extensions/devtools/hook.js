// Runs in the page's MAIN world at document_start (manifest content_scripts world: MAIN).
// Wraps window.WebSocket and window.fetch so every fluxen frame — WebSocket frames and the
// static/HTTP deployment's GET+POST frames — reports itself to the isolated-world bridge via
// window.postMessage. Frames are copied to arrays of bytes; strings stay strings. Oversized
// payloads are capped (2 MiB) and flagged truncated — the panel shows them as raw, not decoded.
//
// WebSocket: every text/binary frame on the socket.
// fetch: only bodies that look like a frame — an acc value/frame (first byte 0x0b) or JSON that
// parses to an action list / an Outflow {dest, …}; ordinary HTML/JS/CSS/boot config is skipped.
(() => {
  if (window.__fluxenAccHook) return;
  window.__fluxenAccHook = true;
  const Orig = window.WebSocket;
  const TAG = "fluxen-acc";
  const MAX_BYTES = 2 * 1024 * 1024;
  let seq = 0;

  function post(msg) {
    window.postMessage(Object.assign({ __fluxenAcc: TAG }, msg), "*");
  }

  function postBinary(id, dir, time, view) {
    const truncated = view.byteLength > MAX_BYTES;
    const slice = truncated ? view.subarray(0, MAX_BYTES) : view;
    post({
      kind: "frame",
      id,
      dir,
      time,
      transport: "binary",
      bytes: Array.from(slice),
      len: view.byteLength,
      truncated,
    });
  }

  function capture(id, dir, data) {
    const time = Date.now();
    if (typeof data === "string") {
      const truncated = data.length > MAX_BYTES;
      post({
        kind: "frame",
        id,
        dir,
        time,
        transport: "text",
        text: truncated ? data.slice(0, MAX_BYTES) : data,
        len: data.length,
        truncated,
      });
      return;
    }
    if (data instanceof ArrayBuffer) {
      postBinary(id, dir, time, new Uint8Array(data));
      return;
    }
    if (ArrayBuffer.isView(data)) {
      postBinary(id, dir, time, new Uint8Array(data.buffer, data.byteOffset, data.byteLength));
      return;
    }
    if (typeof Blob !== "undefined" && data instanceof Blob) {
      data
        .arrayBuffer()
        .then((buf) => postBinary(id, dir, time, new Uint8Array(buf)))
        .catch(() => {});
    }
  }

  function normalizeUrl(url) {
    try {
      return new URL(String(url), location.href).href;
    } catch (e) {
      return String(url);
    }
  }

  function isFrameJson(text) {
    const t = text.trim();
    if (!t || (t[0] !== "[" && t[0] !== "{")) return false;
    try {
      const v = JSON.parse(t);
      if (Array.isArray(v)) {
        return v.length > 0 && v.every((x) => x && typeof x === "object" && typeof x.action === "string");
      }
      return !!v && typeof v === "object" && typeof v.dest === "string";
    } catch (e) {
      return false;
    }
  }

  function postHttpFrame(dir, method, url, status, payload, extra) {
    post(
      Object.assign(
        { kind: "frame", channel: "http", dir, method, url, status, time: Date.now() },
        payload,
        extra || {},
      ),
    );
  }

  function captureHttpBinary(dir, method, url, status, view, extra) {
    if (!view || view.byteLength === 0) return;
    const truncated = view.byteLength > MAX_BYTES;
    const slice = truncated ? view.subarray(0, MAX_BYTES) : view;
    postHttpFrame(dir, method, url, status, {
      transport: "binary",
      bytes: Array.from(slice),
      len: view.byteLength,
      truncated,
    }, extra);
  }

  function captureHttpText(dir, method, url, status, text, extra) {
    if (!isFrameJson(text)) return;
    const truncated = text.length > MAX_BYTES;
    postHttpFrame(dir, method, url, status, {
      transport: "text",
      text: truncated ? text.slice(0, MAX_BYTES) : text,
      len: text.length,
      truncated,
    }, extra);
  }

  function captureHttpBody(dir, method, url, status, body) {
    if (body === null || body === undefined) return;
    if (typeof body === "string") {
      captureHttpText(dir, method, url, status, body);
      return;
    }
    if (body instanceof ArrayBuffer) {
      captureHttpBinary(dir, method, url, status, new Uint8Array(body));
      return;
    }
    if (ArrayBuffer.isView(body)) {
      captureHttpBinary(dir, method, url, status, new Uint8Array(body.buffer, body.byteOffset, body.byteLength));
      return;
    }
    if (typeof Blob !== "undefined" && body instanceof Blob) {
      body
        .arrayBuffer()
        .then((buf) => captureHttpBinary(dir, method, url, status, new Uint8Array(buf)))
        .catch(() => {});
    }
  }

  const OrigFetch = window.fetch;
  if (typeof OrigFetch === "function") {
    function WrappedFetch(input, init) {
      const url = normalizeUrl(input && typeof input === "object" && "url" in input ? input.url : input);
      const method = String((init && init.method) || (input && input.method) || "GET").toUpperCase();
      if (init && init.body !== undefined && init.body !== null) {
        captureHttpBody("out", method, url, null, init.body);
      }
      const promise = OrigFetch.apply(this, arguments);
      if (promise && typeof promise.then === "function") {
        promise.then((res) => {
          try {
            if (!res || typeof res.clone !== "function") return;
            const finalUrl = normalizeUrl(res.url || url);
            const ct = String((res.headers && res.headers.get("content-type")) || "").toLowerCase();
            const looksBinaryOrJson =
              ct.includes("application/octet-stream") ||
              ct.includes("json") ||
              /\.(?:acc|json)(?:$|[?#])/i.test(finalUrl) ||
              finalUrl.includes("/cache/");
            if (!looksBinaryOrJson) return;
            const extra =
              finalUrl !== url || res.redirected
                ? { entry: url, redirected: true }
                : undefined;
            res
              .clone()
              .arrayBuffer()
              .then((buf) => {
                const view = new Uint8Array(buf);
                const binaryType =
                  ct.includes("application/octet-stream") ||
                  /\.acc(?:$|[?#])/i.test(finalUrl);
                if (binaryType) {
                  captureHttpBinary("in", method, finalUrl, res.status, view, extra);
                } else {
                  const text = new TextDecoder().decode(view);
                  captureHttpText("in", method, finalUrl, res.status, text, extra);
                }
              })
              .catch(() => {});
          } catch (e) {}
        }).catch(() => {});
      }
      return promise;
    }
    Object.defineProperty(WrappedFetch, "name", { value: "fetch" });
    window.fetch = WrappedFetch;
  }

  if (typeof Orig === "function") {
    function WrappedWebSocket(url, protocols) {
      const ws =
        protocols === undefined ? new Orig(url) : new Orig(url, protocols);
      const id = ++seq;
      post({ kind: "open", id, url: String(url), time: Date.now() });
      ws.addEventListener("message", (ev) => capture(id, "in", ev.data));
      ws.addEventListener("close", () => post({ kind: "close", id, time: Date.now() }));
      const send = ws.send.bind(ws);
      ws.send = (data) => {
        capture(id, "out", data);
        return send(data);
      };
      return ws;
    }

    WrappedWebSocket.prototype = Orig.prototype;
    for (const k of ["CONNECTING", "OPEN", "CLOSING", "CLOSED"]) {
      WrappedWebSocket[k] = Orig[k];
    }
    Object.defineProperty(WrappedWebSocket, "name", { value: "WebSocket" });
    window.WebSocket = WrappedWebSocket;
  }
})();
