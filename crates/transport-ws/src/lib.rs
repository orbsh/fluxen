//! WebSocket transport implementations (wasm, framework agnostic).
//!
//! Two of them, deliberately: `WsTransport` is one `open` and no retry (the honest minimum, and what a
//! host that manages its own socket wants), and `LiveWs` is the one the reference boot uses — heartbeat,
//! dead-link detection, reconnection with backoff (ADR 0044).

pub mod live;

pub use live::{ConnState, LiveConfig, LiveWs};

// The framework-bound parts (connection-state signals, bridging the byte stream into a framework signal) stay
// in each UI crate; this crate only provides pure `Transport` implementations: connect, emit encodes upstream,
// on yields downstream frames.

use content::Outflow;
use content::codec::ActiveCodec;
use futures::StreamExt;
use futures::stream::{LocalBoxStream, SplitSink};
use futures::{SinkExt, Stream};
use gloo_net::websocket::Message;
use gloo_net::websocket::futures::WebSocket;
use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};
use transport::{Event, Transport};

type SharedRx = Rc<RefCell<futures::channel::mpsc::UnboundedReceiver<Vec<u8>>>>;

/// WebSocket transport. wasm is single-threaded; the send end is an async mutex (a `RefCell`
/// held across `send().await` would panic if a second emit polled mid-send), the receive end an `Rc<RefCell<...>>`.
pub struct WsTransport {
    write: Rc<futures::lock::Mutex<SplitSink<WebSocket, Message>>>,
    rx: SharedRx,
    codec: ActiveCodec,
}

impl WsTransport {
    /// Connect and start the read loop. Downstream frames are bridged into a stream via an internal channel.
    ///
    /// Failure returns an error instead of panicking: being unable to connect (server not up, proxy/handshake
    /// rejected) is a state the page must be able to surface, not a process-level impossibility.
    pub fn new(url: &str, codec: ActiveCodec) -> Result<Self, String> {
        let ws = WebSocket::open(url).map_err(|e| format!("ws open failed: {e:?}"))?;
        let (write, mut read) = ws.split();
        let (tx, rx) = futures::channel::mpsc::unbounded();

        wasm_bindgen_futures::spawn_local(async move {
            while let Some(msg) = read.next().await {
                let bytes = match msg {
                    Ok(Message::Text(t)) => t.into_bytes(),
                    Ok(Message::Bytes(b)) => b,
                    Err(e) => {
                        // The error text is the only diagnosis the page gets; dropping it left a bare EOF.
                        web_sys::console::warn_1(
                            &format!("fluxen transport read failed: {e:?}").into(),
                        );
                        break;
                    }
                };
                // ADR 0044 §2: the transport swallows the pong before any decoder sees it.
                if content::is_transport_frame(&bytes) {
                    continue;
                }
                let _ = tx.unbounded_send(bytes);
            }
        });

        Ok(Self {
            write: Rc::new(futures::lock::Mutex::new(write)),
            rx: Rc::new(RefCell::new(rx)),
            codec,
        })
    }
}

/// Stream wrapper around the shared receiver: under single-threaded wasm several consumers poll the same stream in turn.
struct SharedRxStream(SharedRx);

impl Stream for SharedRxStream {
    type Item = Vec<u8>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.0.borrow_mut().poll_next_unpin(cx)
    }
}

impl Transport for WsTransport {
    fn emit(&self, event: Event) -> Pin<Box<dyn Future<Output = ()>>> {
        let out = Outflow {
            dest: event.name,
            id: event.id,
            data: event.data,
        };
        if let Ok(buf) = self.codec.encode(&out) {
            let msg = match &self.codec {
                ActiveCodec::Json => Message::Text(String::from_utf8(buf).unwrap_or_default()),
                ActiveCodec::Cbor => Message::Bytes(buf),
            };
            let write = Rc::clone(&self.write);
            Box::pin(async move {
                let mut sink = write.lock().await;
                let _ = sink.send(msg).await;
            })
        } else {
            Box::pin(async {})
        }
    }

    fn on(&self) -> LocalBoxStream<'static, Vec<u8>> {
        Box::pin(SharedRxStream(Rc::clone(&self.rx)))
    }
}
