//! A WebSocket that keeps itself alive: heartbeat, dead-link detection, and reconnection with
//! exponential backoff (ADR 0044).
//!
//! `WsTransport` (next to this file) is the honest minimum — one `open`, no retry. This one is what the
//! reference boot uses, because a page that goes deaf when a laptop wakes up is not a page. Three parts,
//! and each one exists because of a specific failure:
//!
//! * **No probe.** A browser cannot send a WebSocket *ping* from JS or wasm, and for a while this transport
//!   answered that by asking in the page's own vocabulary — an uplink `__ping__`, answered by the host with
//!   `__pong__`. That was the framework putting two names on a wire that carries the producer's events, and
//!   it is gone (ADR 0044, revised): asking "are you there" belongs to whoever owns the conversation. A page
//!   that needs an answer says so in its own event, over its own transport.
//! * **A dead window.** Silence past `dead_ms` means the link is gone, and the socket is closed on purpose so
//!   the supervisor starts over. Waiting for the browser to notice a half-open TCP is not a plan: a slept
//!   laptop's socket stays "open" for minutes and nothing is reported. The window is the page's to declare,
//!   because only the page knows whether its conversation is expected to keep talking.
//! * **Backoff with a cap.** 500 ms doubling to 10 s, jittered downward so a fleet recovering from one
//!   restart does not knock in lockstep. The policy lives in `transport::reconnect`, where it is testable
//!   without a browser.
//!
//! What it does not do: resynchronise state. The page keeps rendering what it has, and the host re-sends
//! on connect (both hosts do). Uplinks emitted while the socket is down are queued and flushed on open, up
//! to a bound — a page offline for a minute should not replay a minute of typing into a fresh session.

use content::codec::ActiveCodec;
use futures::channel::mpsc;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use transport::Transport;
use transport::reconnect::DeadWindow;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;
use wasm_bindgen_futures::spawn_local;

/// How many uplinks may wait for a socket. Bounded on purpose: a long outage must not become a burst of
/// stale frames when the connection returns.
const OUTBOX_CAP: usize = 256;

/// What the boot hands over: the two halves, each optional, already validated (ADR 0044 §2). `None` is off —
/// the page said so in its transport policy, and the transport is not going to second-guess it.
pub use transport::reconnect::Policy as LiveConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnState {
    Connecting,
    Open,
    Reconnecting,
    /// Connected once, then gone, and not coming back: `retry: false` was asked for.
    Closed,
}

impl ConnState {
    fn as_str(self) -> &'static str {
        match self {
            Self::Connecting => "connecting",
            Self::Open => "open",
            Self::Reconnecting => "reconnecting",
            Self::Closed => "closed",
        }
    }
}

/// The host's `open`/`close` seam: told `true` on open, `false` when the attempt ends.
type LifecycleHook = Rc<dyn Fn(bool)>;

/// What the supervisors share. Single-threaded wasm, so `Rc<Cell>` is the whole locking story.
struct Shared {
    ws: RefCell<Option<Rc<web_sys::WebSocket>>>,
    /// Uplinks written while the socket was not open, flushed in order on the next `open`.
    outbox: RefCell<Vec<Vec<u8>>>,
    last_inbound: Cell<f64>,
    state: Cell<ConnState>,
    /// The current attempt's end signal — the supervisor's `closed` future. Shared, not a
    /// per-connect local, so the dead-window tick can end the attempt too: a half-open link
    /// never fires close, and waiting for one is the stall ADR 0044 names.
    done: RefCell<Option<futures::channel::oneshot::Sender<()>>>,
    /// Bumped on every connect. A stale socket's late close/error (its handlers are
    /// forgotten, not detached) compares against this and stands down instead of ending
    /// the attempt that replaced it — needed now that the end signal is shared.
    generation: Cell<u32>,
    /// Consecutive failed attempts; reset by a successful open. The backoff counts these.
    attempts: Cell<u32>,
    frames_in: Cell<u64>,
    frames_out: Cell<u64>,
    dropped: Cell<u64>,
    /// Told `true` when a socket opens and `false` when it ends (ADR 0047 §1/§2). The host's `open`
    /// seam speaks its first word from here, which is the only moment the queue is known to be drained.
    lifecycle: RefCell<Option<LifecycleHook>>,
    /// Optional client handshake payload, asked once per socket open (ADR 0084).
    handshake: RefCell<Option<Rc<dyn Fn() -> Option<String>>>>,
    /// Optional client ping payload, asked on the transport's ping interval.
    ping: RefCell<Option<Rc<dyn Fn() -> Option<String>>>>,
}

fn now_ms() -> f64 {
    js_sys::Date::now()
}

/// A debug hatch the gates read: `window.__fluxenConn = {state, attempts, framesIn, framesOut, dropped,
/// silentMs}`. Not API — it is how a browser test can see the socket's opinion of itself, which is
/// otherwise invisible from outside the wasm.
fn publish(shared: &Shared) {
    let Some(win) = web_sys::window() else { return };
    let o = js_sys::Object::new();
    let set = |k: &str, v: JsValue| {
        let _ = js_sys::Reflect::set(&o, &JsValue::from_str(k), &v);
    };
    set("state", JsValue::from_str(shared.state.get().as_str()));
    set(
        "attempts",
        JsValue::from_f64(f64::from(shared.attempts.get())),
    );
    set("framesIn", JsValue::from_f64(shared.frames_in.get() as f64));
    set(
        "framesOut",
        JsValue::from_f64(shared.frames_out.get() as f64),
    );
    set("dropped", JsValue::from_f64(shared.dropped.get() as f64));
    // Absolute, not "how long since": a reader that wants the silence computes it against its own clock,
    // and the value stays meaningful even when nothing has republished the object for a while.
    set("lastInbound", JsValue::from_f64(shared.last_inbound.get()));
    let _ = js_sys::Reflect::set(&win, &JsValue::from_str("__fluxenConn"), &o);
}

/// The reconnecting transport.
pub struct LiveWs {
    shared: Rc<Shared>,
    codec: ActiveCodec,
    rx: Rc<RefCell<mpsc::UnboundedReceiver<Vec<u8>>>>,
}

impl LiveWs {
    /// Open the first connection and start both supervisors. The transport is usable immediately: an
    /// `emit` before the socket opens is queued, not lost.
    /// Tell a listener when the socket comes up and goes down. One listener: the boot has one host.
    pub fn on_lifecycle(&self, told: Rc<dyn Fn(bool)>) {
        *self.shared.lifecycle.borrow_mut() = Some(told);
    }

    /// Ask `f` on every socket open for an optional outer handshake payload (ADR 0084).
    pub fn on_handshake(&self, f: Rc<dyn Fn() -> Option<String>>) {
        *self.shared.handshake.borrow_mut() = Some(f);
    }

    /// Ask `f` every 5 s while the socket is open; a non-empty return is sent as an outer ping frame.
    pub fn on_ping(&self, f: Rc<dyn Fn() -> Option<String>>) {
        *self.shared.ping.borrow_mut() = Some(f);
        let shared = Rc::clone(&self.shared);
        let timer = Closure::<dyn FnMut()>::new(move || {
            if shared.state.get() != ConnState::Open {
                return;
            }
            let ask = shared.ping.borrow().clone();
            if let Some(ask) = ask {
                if let Some(text) = ask().filter(|s| !s.is_empty()) {
                    if let Some(ws) = shared.ws.borrow().as_ref() {
                        let _ = ws.send_with_str(&text);
                    }
                }
            }
        });
        if let Some(win) = web_sys::window() {
            let _ = win.set_interval_with_callback_and_timeout_and_arguments_0(
                timer.as_ref().unchecked_ref(),
                5_000,
            );
            timer.forget();
        }
    }

    pub fn new(url: &str, codec: ActiveCodec, cfg: LiveConfig) -> Result<Self, String> {
        if let Some(window) = cfg.dead {
            window.checked()?;
        }
        if web_sys::window().is_none() {
            return Err("LiveWs: no window (not a browser)".into());
        }
        let (tx, rx) = mpsc::unbounded::<Vec<u8>>();
        let shared = Rc::new(Shared {
            ws: RefCell::new(None),
            outbox: RefCell::new(Vec::new()),
            last_inbound: Cell::new(now_ms()),
            state: Cell::new(ConnState::Connecting),
            done: RefCell::new(None),
            generation: Cell::new(0),
            attempts: Cell::new(0),
            frames_in: Cell::new(0),
            frames_out: Cell::new(0),
            dropped: Cell::new(0),
            lifecycle: RefCell::new(None),
            handshake: RefCell::new(None),
            ping: RefCell::new(None),
        });
        publish(&shared);

        // Supervisor 1 — connect, wait for the socket to die, back off, repeat.
        {
            let shared = Rc::clone(&shared);
            let url = url.to_owned();
            let tx = tx.clone();
            let codec2 = codec.clone();
            spawn_local(async move {
                loop {
                    let closed = connect(&shared, &url, &tx, &codec2);
                    let _ = closed.await;
                    shared.ws.replace(None);
                    let Some(backoff) = cfg.backoff else {
                        // Retry is off: the socket is done, and the page is told so instead of being
                        // left in a state that looks like it is about to reconnect.
                        shared.state.set(ConnState::Closed);
                        publish(&shared);
                        return;
                    };
                    let attempt = shared.attempts.get() + 1;
                    shared.attempts.set(attempt);
                    shared.state.set(ConnState::Reconnecting);
                    publish(&shared);
                    let wait = backoff.wait_ms(attempt, roll_percent());
                    web_sys::console::warn_1(&JsValue::from_str(&format!(
                        "fluxen: link down (attempt {attempt}), retrying in {wait} ms"
                    )));
                    sleep_ms(wait).await;
                }
            });
        }

        // Supervisor 2 — the dead window, if the page declared one (`dead: 10000`). One interval for the
        // page's lifetime; it reads the shared state, so a reconnect does not restart it. Nothing is written
        // to the socket: the question "are you there" is not this framework's to ask (ADR 0044).
        if let Some(window) = cfg.dead {
            let shared = Rc::clone(&shared);
            let every = (window.dead_ms / 2).clamp(250, i32::MAX as u64) as i32;
            let timer = Closure::<dyn FnMut()>::new(move || dead_tick(&shared, window));
            if let Some(win) = web_sys::window() {
                let _ = win.set_interval_with_callback_and_timeout_and_arguments_0(
                    timer.as_ref().unchecked_ref(),
                    every,
                );
                // Live as long as the page: reclaiming it would stop the watch (same reasoning as every other
                // page-lifetime handle in the boot).
                timer.forget();
            }
        }

        Ok(Self {
            shared,
            codec,
            rx: Rc::new(RefCell::new(rx)),
        })
    }

    pub fn state(&self) -> ConnState {
        self.shared.state.get()
    }

    fn write(&self, bytes: Vec<u8>) {
        if self.shared.state.get() == ConnState::Open && self.send_now(&bytes) {
            return;
        }
        let mut out = self.shared.outbox.borrow_mut();
        if out.len() >= OUTBOX_CAP {
            out.remove(0);
            self.shared.dropped.set(self.shared.dropped.get() + 1);
        }
        out.push(bytes);
    }

    fn send_now(&self, bytes: &[u8]) -> bool {
        send_bytes(&self.shared, &self.codec, bytes)
    }
}

/// Write bytes on the current socket, if there is one. Returns whether they went out.
fn send_bytes(shared: &Shared, codec: &ActiveCodec, bytes: &[u8]) -> bool {
    let Some(ws) = shared.ws.borrow().clone() else {
        return false;
    };
    let sent = match codec {
        ActiveCodec::Json => std::str::from_utf8(bytes)
            .map(|text| ws.send_with_str(text).is_ok())
            .unwrap_or(false),
        // `binaryType = arraybuffer` is set at connect, so a `Uint8Array` here is the `acc` binary frame itself.
        ActiveCodec::Acc => ws.send_with_u8_array(bytes).is_ok(),
    };
    if sent {
        shared.frames_out.set(shared.frames_out.get() + 1);
    }
    sent
}

impl Transport for LiveWs {
    fn emit(&self, bytes: Vec<u8>) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()>>> {
        self.write(bytes);
        Box::pin(async {})
    }

    fn on(&self) -> futures::stream::LocalBoxStream<'static, Vec<u8>> {
        use futures::StreamExt;
        struct SharedRx(Rc<RefCell<mpsc::UnboundedReceiver<Vec<u8>>>>);
        impl futures::Stream for SharedRx {
            type Item = Vec<u8>;
            fn poll_next(
                self: std::pin::Pin<&mut Self>,
                cx: &mut std::task::Context<'_>,
            ) -> std::task::Poll<Option<Self::Item>> {
                self.0.borrow_mut().poll_next_unpin(cx)
            }
        }
        Box::pin(SharedRx(Rc::clone(&self.rx)))
    }
}

/// One connection attempt: build the socket, wire its handlers, hand back a future that resolves when the
/// attempt is over (close, or an error the browser does not follow with a close).
fn connect(
    shared: &Rc<Shared>,
    url: &str,
    tx: &mpsc::UnboundedSender<Vec<u8>>,
    codec: &ActiveCodec,
) -> futures::channel::oneshot::Receiver<()> {
    let (done, closed) = futures::channel::oneshot::channel::<()>();
    // The sender lives on Shared so the tick can end the attempt (ADR 0044).
    *shared.done.borrow_mut() = Some(done);
    let this_gen = shared.generation.get().wrapping_add(1);
    shared.generation.set(this_gen);

    let ws = match web_sys::WebSocket::new(url) {
        Ok(ws) => Rc::new(ws),
        Err(_) => {
            if let Some(tx) = shared.done.borrow_mut().take() {
                let _ = tx.send(());
            }
            return closed;
        }
    };
    ws.set_binary_type(web_sys::BinaryType::Arraybuffer);

    {
        let shared = Rc::clone(shared);
        let ws_open = Rc::clone(&ws);
        let codec = ActiveCodec::clone(codec);
        let onopen = Closure::<dyn FnMut()>::new(move || {
            shared.attempts.set(0);
            shared.state.set(ConnState::Open);
            shared.last_inbound.set(now_ms());
            publish(&shared);
            // Optional outer handshake frame, always text, before any business frame (ADR 0084).
            let handshake = shared.handshake.borrow().clone();
            if let Some(ask) = handshake {
                let payload = ask();
                if let Some(text) = payload.filter(|s| !s.is_empty()) {
                    let _ = ws_open.send_with_str(&text);
                }
            }
            // Flush what waited: this is what keeps an emit made during a reconnect from vanishing.
            let pending: Vec<Vec<u8>> = shared.outbox.borrow_mut().drain(..).collect();
            let mut lost = 0u64;
            for (i, bytes) in pending.iter().enumerate() {
                // The flush honours the codec like `send_bytes`: a JSON frame goes as text, an `acc`
                // frame as bytes. Sending both as binary broke a JSON host on reconnect.
                let sent = match &codec {
                    ActiveCodec::Json => std::str::from_utf8(bytes)
                        .map(|text| ws_open.send_with_str(text).is_ok())
                        .unwrap_or(false),
                    ActiveCodec::Acc => ws_open.send_with_u8_array(bytes).is_ok(),
                };
                if sent {
                    shared.frames_out.set(shared.frames_out.get() + 1);
                } else {
                    // A failing socket loses this frame and every one behind it; count them all
                    // (the old code counted one and dropped the rest without a trace).
                    lost = pending.len() as u64 - i as u64;
                    break;
                }
            }
            if lost > 0 {
                shared.dropped.set(shared.dropped.get() + lost);
            }
            // The host's `open` seam runs HERE, after the flush: it is the first word of this
            // connection, and it cannot land in a queue that is about to disappear (ADR 0047 §1).
            let told = shared.lifecycle.borrow().clone();
            if let Some(told) = told {
                told(true);
            }
        });
        ws.set_onopen(Some(onopen.as_ref().unchecked_ref()));
        onopen.forget();
    }

    {
        let shared = Rc::clone(shared);
        let tx = tx.clone();
        let onmessage =
            Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |e: web_sys::MessageEvent| {
                let data = e.data();
                let bytes: Option<Vec<u8>> = if let Some(text) = data.as_string() {
                    if text == "0" {
                        shared.last_inbound.set(now_ms());
                        return;
                    }
                    Some(text.into_bytes())
                } else {
                    data.dyn_ref::<js_sys::ArrayBuffer>()
                        .map(|buf| js_sys::Uint8Array::new(buf).to_vec())
                };
                let Some(bytes) = bytes else { return };
                shared.last_inbound.set(now_ms());
                shared.frames_in.set(shared.frames_in.get() + 1);
                let _ = tx.unbounded_send(bytes);
                publish(&shared);
            });
        ws.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
        onmessage.forget();
    }

    {
        // One `end` per handler: the oneshot may be taken by whichever fires first, and both handlers
        // need their own handle to try.
        let end = |shared: Rc<Shared>, this_gen: u32| {
            move || {
                if shared.generation.get() != this_gen {
                    return; // a stale socket: this attempt is already over
                }
                // One helper for both enders (dead tick and socket close/error): the state
                // becomes Reconnecting and the supervisor's oneshot resolves, so a half-open
                // link does not stall for a close event that never comes (ADR 0044).
                declare_attempt_over(&shared.state, &shared.done);
                // Frames that never reached the wire belong to the connection that just died, and they
                // are not carried into the next one (ADR 0047 §2). A click from the previous session,
                // replayed into a new one, is an action nobody claims — worse than losing it, so it is
                // dropped here with a count, not silently at the next open.
                let dropped = {
                    let mut out = shared.outbox.borrow_mut();
                    let n = out.len();
                    out.clear();
                    n
                };
                if dropped > 0 {
                    web_sys::console::warn_1(
                        &format!("fluxen: {dropped} unsent frame(s) dropped with the connection")
                            .into(),
                    );
                }
                let told = shared.lifecycle.borrow().clone();
                if let Some(told) = told {
                    told(false);
                }
                publish(&shared);
            }
        };
        let onerror = Closure::<dyn FnMut()>::new(end(Rc::clone(shared), this_gen));
        ws.set_onerror(Some(onerror.as_ref().unchecked_ref()));
        onerror.forget();

        let onclose = Closure::<dyn FnMut()>::new(end(Rc::clone(shared), this_gen));
        ws.set_onclose(Some(onclose.as_ref().unchecked_ref()));
        onclose.forget();
    }

    shared.ws.replace(Some(ws));
    closed
}

/// End the current attempt: the state becomes `Reconnecting` and the supervisor's
/// `closed` future is resolved, so the next connection starts without waiting for a
/// browser close event that a half-open link will not produce (ADR 0044). Called by
/// the deliberate dead-link close in `tick` and by the socket's own close/error handlers.
fn declare_attempt_over(
    state: &std::cell::Cell<ConnState>,
    done: &std::cell::RefCell<Option<futures::channel::oneshot::Sender<()>>>,
) {
    state.set(ConnState::Reconnecting);
    // End the attempt for the supervisor. Taking the sender means the first caller
    // wins (dead-tick vs a late close/error) and a second call is a no-op.
    if let Some(tx) = done.borrow_mut().take() {
        let _ = tx.send(());
    }
}

/// The dead window's tick: silence past the window means the link is gone, so the socket is closed on purpose
/// and the supervisor starts over. Nothing is sent — with no probe, silence is only evidence where the page
/// said its conversation keeps talking (ADR 0044).
fn dead_tick(shared: &Rc<Shared>, window: DeadWindow) {
    if shared.state.get() != ConnState::Open {
        return;
    }
    let silent = now_ms() - shared.last_inbound.get();
    if silent >= window.dead_ms as f64 {
        web_sys::console::warn_1(&JsValue::from_str(&format!(
            "fluxen: {silent:.0} ms of silence — closing the socket to reconnect"
        )));
        if let Some(ws) = shared.ws.borrow().as_ref() {
            let _ = ws.close();
        }
        declare_attempt_over(&shared.state, &shared.done);
        publish(shared);
    }
}

fn roll_percent() -> u32 {
    (js_sys::Math::random() * 100.0) as u32
}

/// A pending timeout, released with the future that awaited it.
///
/// `Closure::once_into_js` cannot be used for this timer: it hands JS a function that releases itself
/// on the first call, so a second call traps in wasm-bindgen's trampoline (`_wbg_cb_unref` on freed
/// state → `unreachable`) and the trap carries no panic message — the failure looks like a silent wasm
/// abort with only function numbers in the stack. Holding the closure here and clearing the timeout on
/// drop means a stray second fire cannot happen: the callback is gone when the wait is abandoned.
struct Timer {
    window: web_sys::Window,
    id: i32,
    _cb: Closure<dyn FnMut()>,
}

impl Drop for Timer {
    fn drop(&mut self) {
        self.window.clear_timeout_with_handle(self.id);
    }
}

fn sleep_ms(ms: u64) -> impl std::future::Future<Output = ()> {
    let (tx, rx) = futures::channel::oneshot::channel::<()>();
    // One send, whichever way it arrives: a callback that fires after the waiter gave up finds the
    // sender taken and does nothing.
    let tx = Rc::new(RefCell::new(Some(tx)));
    let cb = {
        let tx = Rc::clone(&tx);
        Closure::<dyn FnMut()>::new(move || {
            if let Some(tx) = tx.borrow_mut().take() {
                let _ = tx.send(());
            }
        })
    };
    let timer = web_sys::window().map(|window| {
        let id = window
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                cb.as_ref().unchecked_ref(),
                ms.min(i32::MAX as u64) as i32,
            )
            .unwrap_or(0);
        Timer {
            window,
            id,
            _cb: cb,
        }
    });
    async move {
        let _ = rx.await;
        drop(timer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dead-link signal (ADR 0044). The old tick closed the socket and set the
    /// state, but never resolved the supervisor's oneshot — so the supervisor waited
    /// for a close event that a half-open link never produces, for minutes.
    #[test]
    fn declaring_the_link_dead_ends_the_attempt() {
        let state = std::cell::Cell::new(ConnState::Open);
        let (tx, mut rx) = futures::channel::oneshot::channel::<()>();
        let done = std::cell::RefCell::new(Some(tx));
        declare_attempt_over(&state, &done);
        assert_eq!(state.get(), ConnState::Reconnecting);
        assert!(
            matches!(rx.try_recv(), Ok(Some(()))),
            "the supervisor's attempt must end here, not wait for a browser event"
        );
    }
}
