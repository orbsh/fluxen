//! The acc decoder for the DevTools extension.
//!
//! ADR 0080: a browser-side decoder reuses the same Rust codec compiled to wasm — this crate is
//! that decoder, not a second implementation. The extension panel calls `decode` over the raw
//! wasm ABI (no wasm-bindgen): input bytes are copied into `alloc`'d memory, the reply is a
//! length-prefixed UTF-8 JSON string in wasm memory, freed by `release`.
//!
//! Reply JSON is `{"ok":true,"value":<decoded JSON>}` or `{"ok":false,"error":"..."}`.
//! Modes: 0 = downlink action list (`Vec<Content<Accrete>>`), 1 = uplink `Outflow`,
//! 2 = auto (downlink, then uplink) for a binary frame whose direction is not pinned.

/// Result buffer layout: [u32 little-endian json length][json bytes].
fn reply(json: String) -> u32 {
    let bytes = json.into_bytes();
    let mut out = Vec::with_capacity(4 + bytes.len());
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&bytes);
    // Boxed slice: the allocation layout is exactly (4 + json len) bytes, so `release` can
    // reconstruct it as Vec<u8> with len == capacity without allocator-layout mismatch.
    Box::leak(out.into_boxed_slice()).as_mut_ptr() as u32
}

fn ok_reply(json: String) -> u32 {
    reply(format!("{{\"ok\":true,\"value\":{json}}}"))
}

fn err_reply(msg: impl std::fmt::Display) -> u32 {
    let quoted = serde_json::to_string(&msg.to_string())
        .unwrap_or_else(|_| "\"decode error\"".to_string());
    reply(format!("{{\"ok\":false,\"error\":{quoted}}}"))
}

fn decode_downlink(bytes: &[u8]) -> Result<String, String> {
    let frame: Vec<content::Content<accrete::Accrete>> =
        acc::decode_frame(bytes).map_err(|e| format!("downlink: {e}"))?;
    serde_json::to_string(&frame).map_err(|e| format!("downlink json: {e}"))
}

fn decode_uplink(bytes: &[u8]) -> Result<String, String> {
    let out: content::Outflow = acc::decode_frame(bytes).map_err(|e| format!("uplink: {e}"))?;
    serde_json::to_string(&out).map_err(|e| format!("uplink json: {e}"))
}

/// Allocate `len` zeroed bytes for the JS side to write an input frame into.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: u32) -> u32 {
    // Boxed slice: after `release(ptr, len)` the allocation layout is exactly `len` bytes.
    Box::leak(vec![0u8; len as usize].into_boxed_slice()).as_mut_ptr() as u32
}

/// Free a buffer previously returned by `alloc` or `decode`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn release(ptr: u32, len: u32) {
    if ptr != 0 && len != 0 {
        // SAFETY: the pointer and length come from a leaked Vec<u8> on the JS side of this ABI.
        drop(unsafe { Vec::from_raw_parts(ptr as *mut u8, len as usize, len as usize) });
    }
}

/// Decode one framed acc message; returns a pointer to the length-prefixed reply JSON.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn decode(ptr: u32, len: u32, mode: u32) -> u32 {
    if len == 0 {
        return err_reply("empty frame");
    }
    // SAFETY: `ptr`/`len` come from `alloc` in the same wasm memory; the caller frees it after.
    let bytes = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) };
    if bytes.first() != Some(&acc::VERSION) {
        let first = bytes
            .first()
            .map(|b| format!("{b:#04x}"))
            .unwrap_or_else(|| "empty".to_string());
        return err_reply(format!(
            "not an acc frame (first byte {first}, expected {:#04x})",
            acc::VERSION
        ));
    }
    let result = match mode {
        0 => decode_downlink(bytes),
        1 => decode_uplink(bytes),
        _ => decode_downlink(bytes).or_else(|_| decode_uplink(bytes)),
    };
    match result {
        Ok(json) => ok_reply(json),
        Err(e) => err_reply(e),
    }
}

/// Value-layer probe: decode one unframed generic value (what addon modules exchange).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn decode_value(ptr: u32, len: u32) -> u32 {
    if len == 0 {
        return err_reply("empty value");
    }
    // SAFETY: same ABI as `decode`.
    let bytes = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) };
    match acc::decode_value_bytes(bytes) {
        Ok(v) => match serde_json::to_string(&v) {
            Ok(json) => ok_reply(json),
            Err(e) => err_reply(format!("value json: {e}")),
        },
        Err(e) => err_reply(format!("value: {e}")),
    }
}

