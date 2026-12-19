// Service worker: keeps the last frames of each inspected tab and fans them out to open DevTools
// panels. Relayed frames never leave the browser (no network, no storage).
const MAX_FRAMES = 400;

/** @type {Map<number, {frames: object[], ports: Set<chrome.runtime.Port>}>} */
const tabs = new Map();

function state(tabId) {
  let s = tabs.get(tabId);
  if (!s) {
    s = { frames: [], ports: new Set() };
    tabs.set(tabId, s);
  }
  return s;
}

chrome.runtime.onConnect.addListener((port) => {
  if (port.name !== "panel") return;
  let tabId = null;
  port.onMessage.addListener((msg) => {
    if (!msg) return;
    if (msg.type === "hello" && typeof msg.tabId === "number") {
      tabId = msg.tabId;
      const s = state(tabId);
      s.ports.add(port);
      port.postMessage({ type: "snapshot", frames: s.frames });
    } else if (msg.type === "clear" && tabId !== null) {
      state(tabId).frames = [];
    }
  });
  port.onDisconnect.addListener(() => {
    if (tabId !== null) {
      const s = tabs.get(tabId);
      if (s) s.ports.delete(port);
    }
  });
});

chrome.runtime.onMessage.addListener((msg, sender) => {
  if (!msg || msg.__fluxenAcc !== "fluxen-acc" || !sender.tab) return;
  const s = state(sender.tab.id);
  s.frames.push(msg);
  if (s.frames.length > MAX_FRAMES) s.frames.splice(0, s.frames.length - MAX_FRAMES);
  for (const p of s.ports) {
    try {
      p.postMessage({ type: "frame", frame: msg });
    } catch (e) {
      s.ports.delete(p);
    }
  }
});

// Read-only state hook for local smoke tests (`chrome.runtime` service worker target over CDP).
globalThis.__fluxenAccDebug = () => ({
  tabs: [...tabs].map(([id, s]) => ({
    id,
    frames: s.frames.length,
    last: s.frames[s.frames.length - 1] || null,
  })),
});
