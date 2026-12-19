// Runs in the page's MAIN world at document_start (manifest content_scripts world: MAIN).
// Wraps window.WebSocket so every opened socket reports its frames to the isolated-world bridge
// via window.postMessage. Frames are copied to arrays of bytes; strings stay strings. Oversized
// payloads are capped (2 MiB) and flagged truncated — the panel shows them as raw, not decoded.
(() => {
  if (window.__fluxenAccHook) return;
  window.__fluxenAccHook = true;
  const Orig = window.WebSocket;
  if (typeof Orig !== "function") return;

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
})();
