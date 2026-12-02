//! The transport abstraction between the UI and the server: it only handles the flow of bytes in and out, and does not care about codec or frame semantics.
//!
//! Decoding (`content::codec`) and dispatch (the UI store logic) live on the consumer side;
//! an implementer carries the already-encoded uplink bytes, and yields the raw downlink frames as a stream.
#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unwrap_in_result,
        clippy::panic_in_result_fn
    )
)]

pub mod reconnect;

use futures::stream::LocalBoxStream;
use std::future::Future;
use std::pin::Pin;

/// The transport trait: emit out, on in.
///
/// It moves bytes and nothing else (ADR 0040 §1, "bytestream only"): the boot encodes an `Outflow` once with the
/// page's codec, and an implementer carries the bytes, choosing only the frame type its own protocol needs. The
/// byte-stream-level abstraction makes ws / http(SSE+POST) interchangeable:
/// - ws: one duplex connection, `on` returns the stream of received frames
/// - http: POST uplink + SSE downlink, `on` returns the stream of SSE data frames (ADR 0001)
pub trait Transport {
    /// Send one already-encoded uplink frame.
    fn emit(&self, bytes: Vec<u8>) -> Pin<Box<dyn Future<Output = ()>>>;

    /// Subscribe to the raw byte stream of the server's downlink frames.
    fn on(&self) -> LocalBoxStream<'static, Vec<u8>>;
}
