// Isolated world, document_start: relays the MAIN-world hook's postMessage traffic to the
// extension background service worker (which keeps a small per-tab ring buffer for the panel).
(() => {
  const TAG = "fluxen-acc";
  window.addEventListener("message", (ev) => {
    if (ev.source !== window) return;
    const d = ev.data;
    if (!d || d.__fluxenAcc !== TAG) return;
    try {
      chrome.runtime.sendMessage(d, () => {
        // The panel may not be open yet; the background still buffers the frame.
        void chrome.runtime.lastError;
      });
    } catch (e) {
      // Extension context invalidated (reload); nothing to relay to.
    }
  });
})();
