// The acc decoder, loaded from acc_decoder.wasm — fluxen's own Rust codec compiled to wasm
// (ADR 0080: a browser-side decoder reuses the codec instead of re-implementing the format).
//
// The wasm ABI is hand-rolled (no wasm-bindgen): alloc/release for input bytes, decode returns a
// pointer to [u32 LE json length][json bytes]. Every call replies with
// `{ok: true, value}` or `{ok: false, error}`.

export const DOWNLINK = 0; // Vec<Content<Accrete>> action list
export const UPLINK = 1; // Outflow { dest, id?, data }
export const AUTO = 2; // downlink, then uplink

export async function createDecoder(url) {
  const res = await fetch(url);
  if (!res.ok) throw new Error(`decoder fetch failed: ${res.status}`);
  return createDecoderFromBytes(await res.arrayBuffer());
}

export async function createDecoderFromBytes(bytes) {
  const { instance } = await WebAssembly.instantiate(bytes, {});
  return wrap(instance);
}

function wrap(instance) {
  const ex = instance.exports;

  function call(fn, bytes, extra) {
    if (!(bytes instanceof Uint8Array)) bytes = new Uint8Array(bytes);
    const len = bytes.byteLength;
    const ptr = ex.alloc(len) >>> 0;
    if (len) new Uint8Array(ex.memory.buffer, ptr, len).set(bytes);
    let outPtr;
    try {
      outPtr = (extra === undefined ? ex[fn](ptr, len) : ex[fn](ptr, len, extra)) >>> 0;
    } finally {
      ex.release(ptr, len);
    }
    const view = new DataView(ex.memory.buffer);
    const outLen = view.getUint32(outPtr, true);
    const out = new Uint8Array(ex.memory.buffer, outPtr + 4, outLen).slice();
    ex.release(outPtr, 4 + outLen);
    const text = new TextDecoder().decode(out);
    try {
      return JSON.parse(text);
    } catch (e) {
      return { ok: false, error: `decoder reply is not JSON: ${e}` };
    }
  }

  return {
    decode: (bytes, mode = AUTO) => call("decode", bytes, mode),
    decodeValue: (bytes) => call("decode_value", bytes),
  };
}
