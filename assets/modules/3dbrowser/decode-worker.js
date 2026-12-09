// The decode half of 3dbrowser. It owns every synchronous step that used to block the page:
// GLB parsing, JPEG decoding and sRGB conversion. The main thread only uploads the finished CPU
// model to WebGL. A page switch terminates this worker, which is the cancellation path.
import init, { decode_model } from "./browser3d.js";

let ready = null;

function ensure() {
  if (!ready) ready = init();
  return ready;
}

self.onmessage = async (event) => {
  const { serial, url } = event.data || {};
  try {
    await ensure();
    const response = await fetch(url);
    if (!response.ok) {
      throw new Error(`${response.status} ${response.statusText}`);
    }
    const bytes = new Uint8Array(await response.arrayBuffer());
    const model = decode_model(url, bytes);
    self.postMessage({ serial, ok: true, bytes: model }, [model.buffer]);
  } catch (error) {
    self.postMessage({ serial, ok: false, error: String(error) });
  }
};