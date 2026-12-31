use crate::hooks::LoomState;
use crate::render::dispatch;
use accrete::{Accrete, AccreteOps};
use content::codec::ActiveCodec;
use content::{Content, PatchKind, SetData};
use leptos::prelude::*;
use serde_json::{Map, Value, to_value};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::RwLock;
use transport::Transport;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

/// Table of registered stamp definitions (ADR 0037: a definition is a node tree, a value is a whole-value replacement).
///
/// It lives on `Ctx`, not in a process static: a stamp is vocabulary of *this* drawing, and a page may hold
/// several instances (one per region, docs/why-not-json-render.md §5) whose producers register the same name independently.
pub type StampTable = std::sync::Arc<RwLock<accrete::template::Templates>>;

/// The op-level twin of `StampTable` (ADR 0037, amended 2026-12-21): definitions whose bodies are
/// actions, instantiated by a frame-level `stamp` action.
pub type OpTable = std::sync::Arc<RwLock<crate::op_tmpl::OpTemplates>>;

/// Globally shared state container: owns layout, data, lists, and transport send/receive.
///
/// The named tables follow one rule — **a table is named by what it holds**: `data` holds display
/// nodes (`Accrete`), `list` holds rows, `vals` holds bare `Value`s; `layout` is one root and not a
/// table. `scope: local` on a channel is therefore a DIRECTION (a write that never leaves the page),
/// not another name for the `vals` table.
///
/// `loom` is the render-time environment: `loom_` injects its own
/// `LoomState` and clones `Ctx` for the subtree, so ownership follows the
/// clone chain; sibling branches each keep their own clone and cannot pollute
/// each other. Nested looms shadow the outer one.
/// per-key signal slot: the outer map holds only handles (the outer map is written only when the key set changes),
/// values are published through the inner signal — an update to one key does not notify subscribers of other keys.
/// A list slot (ADR 0067): the rows, and whether the area has been cast — the drawing's `children`
/// written into it. A world write that arrives before a container's first draw creates the slot
/// with `cast: false`; that draw splices the drawing's rows in front and flips it, so "the default,
/// then the additions" is one table from then on.
///
/// The outer `Arc` lets a render closure hold the whole list without copying it; the inner
/// `Arc<Accrete>` makes "add one row" need only a pointer instead of deep-copying every existing
/// row — that once made every append an O(rows) deep copy, slower the more messages there were
/// (O(n²)). The row contents are shared, so changing a row needs `Arc::make_mut` (in place when
/// exclusive, clone that row when shared).
#[derive(Clone, Debug, Default)]
pub struct ListState {
    pub rows: std::sync::Arc<Vec<std::sync::Arc<Accrete>>>,
    /// The area has been spoken for: a drawing cast its `children` here, or a whole-table `set`
    /// took it. A cast slot is never cast again — that is what keeps the rows across a redraw.
    pub cast: bool,
    /// How many rows the casting drawing contributed; `0` when a whole-table `set` took the area.
    /// A later drawing compares its own `children` count with it and warns on a mismatch: what is
    /// on screen is then not what this drawing declares (ADR 0067, decision 5).
    pub cast_rows: usize,
}
pub type ListSlot = RwSignal<ListState>;
pub type DataSlot = RwSignal<Option<std::sync::Arc<Accrete>>>;
/// Bare Value slot — one entry of the `vals` table (ADR 0008): event data is not a display shape,
/// it lives on a plane separate from data (Accrete).
pub type ValueSlot = RwSignal<Option<Value>>;

/// The slot a page's options live in unless the mount options name another (ADR 0038 §2, revised): ONE slot holding
/// one object whose members are the options. An option is not a kind of thing — it is a value, read through
/// the ordinary planes with the ordinary `path`, which is why nothing below it needs machinery of its own.
pub const DEFAULT_CONFIG_SLOT: &str = "__CONFIG__";

/// The seams a host takes over (ADR 0047). Empty by default: a page that names none behaves exactly
/// as before, which is how a renderer grows a hook surface without changing anyone's page.
///
/// Callbacks are `Rc<dyn Fn>` because `Ctx` is cloned freely across the tree; a hook is shared, not
/// copied, so the host registers one closure and every clone sees it.
/// One slot observer: `(name, value)` after the write (ADR 0047 §4).
pub type SlotObserver = std::sync::Arc<dyn Fn(&str, Option<&Accrete>) + Send + Sync>;
/// What a dest rewriter decides (ADR 0047 §5): leave the payload, replace it, or drop the
/// whole frame. `Drop` is the fail-closed answer when the rewriter threw — an un-rewritten
/// payload is not a safe fallback for a rewriter that does redaction or auth.
pub enum DestRewrite {
    Keep,
    Replace(Value),
    Drop,
}
/// One uplink rewriter: given `(dest, data)`, decide the payload.
pub type DestRewriter = std::sync::Arc<dyn Fn(&str, Value) -> DestRewrite + Send + Sync>;
/// One root observer: the `create` seam, called with the new layout.
pub type RootObserver = std::sync::Arc<dyn Fn(&Accrete) + Send + Sync>;

/// Upload progress: bytes moved and the total when known (`None` = unknown).
pub type UploadProgress = std::sync::Arc<dyn Fn(u64, Option<u64>) + Send + Sync>;
/// The upload finished: the host's JSON value, or the error text shown in the field.
pub type UploadDone = std::sync::Arc<dyn Fn(Result<Value, String>) + Send + Sync>;
/// Stop the in-flight upload (new pick, remove, reset, unmount).
pub type UploadCancel = std::sync::Arc<dyn Fn() + Send + Sync>;
/// What the host needs to run one upload (ADR 0074): the browser File, the node's id for routing,
/// and the two callbacks. The renderer never learns the protocol, endpoint or credentials.
pub struct UploadCall {
    pub id: Option<String>,
    pub progress: UploadProgress,
    pub done: UploadDone,
}
/// The host's upload capability: hands one file to JS, returns the cancel handle.
pub type UploadHook =
    std::sync::Arc<dyn Fn(web_sys::File, UploadCall) -> UploadCancel + Send + Sync>;

#[derive(Clone, Default)]
pub struct Hooks {
    /// `(slot, callback)`: a value landed in that slot — `"*"` matches every name. Called AFTER the
    /// write, deferred, so a slow observer cannot hold up the render that the write just triggered.
    pub slots: Vec<(String, SlotObserver)>,
    /// The root was replaced (`create`): the whole page, not one slot (ADR 0047 §3). Called after the
    /// layout is set, and it does not produce "all slots are now empty" notifications.
    pub create: Option<RootObserver>,
    /// `(dest, callback)`: the uplink, before it is encoded. `None` leaves the payload as it is; a
    /// value replaces it. Synchronous by necessity — the frame cannot leave without the answer.
    pub dests: Vec<(String, DestRewriter)>,
    /// `hooks.upload` (ADR 0074): absent = the upload field renders disabled and warns.
    pub upload: Option<UploadHook>,
}

#[derive(Clone)]
pub struct Ctx {
    pub transport: LeptosTransport,
    pub codec: ActiveCodec,
    pub layout: RwSignal<Accrete>,
    pub data: RwSignal<HashMap<String, DataSlot>>,
    pub list: RwSignal<HashMap<String, ListSlot>>,
    /// The `vals` table: named Value slots that `scope: local` writes land in and subscribers read.
    pub vals: RwSignal<HashMap<String, ValueSlot>>,
    /// The name of the slot this page's options live in (ADR 0038 §2, revised); `None` when the page asked
    /// for none (`config: ""` in the mount options). Options are not a plane of their own: the slot is a slot, the object
    /// in it is a value, and the page's own half is the `vals` table every other control already writes.
    pub config: RwSignal<Option<String>>,
    /// Drag session (ADR 0034): `Some` means "a drag is in flight", and what it holds is that source frame node
    /// itself — the cargo is its own subtree, so there is no second parallel structure (a copy and the original would sooner or later
    /// disagree). This is the only cross-component transient state in the renderer: source and drop target sit apart with other nodes between them, and a local signal
    /// cannot reach across. It enters no slot and never goes on the wire: "who is in flight, over what" is a fact of the browser, not
    /// of the producer's tree. There can be only one copy of it; each component keeping its own is the opposite of this design.
    pub drag: RwSignal<Option<Accrete>>,
    /// Permanent owner of the slots: the app root scope captured at Ctx::new.
    /// If a slot were built inside the scope of the frame-consuming Effect, an Effect rerun would dispose its storage,
    /// and what is left in the outer map is a dead handle (panic: already disposed).
    pub owner: Owner,
    pub loom: Option<Arc<LoomState>>,
    /// The host's seams (ADR 0047): empty until a page names one.
    pub hooks: Hooks,
    /// Stamps registered by *this* instance's producer (ADR 0037, docs/why-not-json-render.md §5). Cloned handles share one
    /// table, so a subtree's `Ctx` sees what the instance registered and nothing from another instance.
    pub tmpl: StampTable,
    /// Op templates registered by *this* instance's producer (ADR 0037, amended 2026-12-21):
    /// bodies are actions, instantiated by a frame-level `stamp` action.
    pub op_tmpl: OpTable,
    /// Slot values written since the last drain, one entry per name — the newest (ADR 0047 §4). A map
    /// instead of a queue: a host that watches a slot wants its current value, not every intermediate.
    pub pending: RwSignal<HashMap<String, Arc<Accrete>>>,
    /// Picker live-option request state (ADR 0116): latest outstanding ask token per (slot, path).
    pub asks: RwSignal<HashMap<(String, Vec<String>), String>>,
    /// Subtrees known loaded (cleared when the whole slot is replaced or rows leave).
    pub loaded: RwSignal<std::collections::HashSet<(String, Vec<String>)>>,
}

/// The UI side holds the transport plus the downstream frame signal. wasm is single-threaded, shared through Rc.
#[derive(Clone)]
pub struct LeptosTransport {
    /// wasm is single-threaded; SendWrapper makes the Rc satisfy the Send bound of leptos component closures
    /// (the same approach as the former WebSocketHandle).
    pub inner: send_wrapper::SendWrapper<std::rc::Rc<dyn Transport>>,
    /// The **batch** of downstream frames not yet processed; bridged from the transport.on() read loop.
    ///
    /// A queue rather than "the latest frame": the read loop can take several frames back to back (an unbounded channel is always ready),
    /// and the Effect only runs at a microtask boundary. With a latest-value signal the later frame overwrites the earlier one; the symptom is "the layout pushed
    /// on connect is lost, the view is blank" — that is dropped frames, not a rendering problem. Order is semantic here: a layout must be applied before
    /// its subsequent set/append.
    pub frame: RwSignal<Vec<Vec<u8>>>,
}

/// Apply the host's uplink rewriters (ADR 0047 §5): a matcher for `name` runs before `"*"`,
/// and `None` leaves the payload as it is.
fn apply_dests(dests: &[(String, DestRewriter)], name: &str, mut content: Value) -> Option<Value> {
    // Named matchers first, then `"*"` (ADR 0047 §5). Within each group, registration order.
    // `Drop` ends the walk and refuses the frame — the fail-closed answer.
    for (_, rewrite) in dests
        .iter()
        .filter(|(w, _)| w == name)
        .chain(dests.iter().filter(|(w, _)| w == "*"))
    {
        match rewrite(name, content.clone()) {
            DestRewrite::Keep => {}
            DestRewrite::Replace(replaced) => content = replaced,
            DestRewrite::Drop => return None,
        }
    }
    Some(content)
}

impl Ctx {
    /// Assembly: pass in an already connected transport (lib.rs picks the implementation per feature).
    /// Framework bridge: `spawn_local` reads the stream and writes the `frame` signal, and an Effect consumes, decodes and dispatches.
    /// # Panics
    /// Construct only inside a leptos owner scope (at mount/render time); without an owner there is
    /// no reactive graph, and construction itself has no basis — this is a runtime invariant, not a returnable error.
    #[allow(clippy::expect_used)]
    pub fn new(transport: std::rc::Rc<dyn Transport>, codec: ActiveCodec) -> Self {
        let frame = RwSignal::new(Vec::new());
        let layout = RwSignal::new(Accrete::text(Default::default()));
        let data = RwSignal::new(HashMap::new());
        let list = RwSignal::new(HashMap::new());
        let vals = RwSignal::new(HashMap::new());
        let config = RwSignal::new(Some(DEFAULT_CONFIG_SLOT.to_string()));
        let drag = RwSignal::new(None);
        let asks = RwSignal::new(HashMap::new());
        let loaded = RwSignal::new(std::collections::HashSet::new());

        // Read loop: transport.on() -> frame signal
        {
            let mut stream = transport.on();
            let frame_writer = frame;
            leptos::task::spawn_local(async move {
                use futures::StreamExt;
                while let Some(bytes) = stream.next().await {
                    frame_writer.update(|q| q.push(bytes));
                }
            });
        }

        let ctx = Ctx {
            transport: LeptosTransport {
                inner: send_wrapper::SendWrapper::new(transport),
                frame,
            },
            codec,
            layout,
            data,
            list,
            vals,
            config,
            drag,
            asks,
            loaded,
            owner: Owner::current().expect("Ctx::new requires a reactive owner"),
            loom: None,
            hooks: Hooks::default(),
            tmpl: Arc::new(RwLock::new(accrete::template::Templates::new())),
            op_tmpl: Arc::new(RwLock::new(crate::op_tmpl::OpTemplates::new())),
            pending: RwSignal::new(HashMap::new()),
        };

        // Consume downstream frames and dispatch
        let ctx_clone = ctx.clone();
        Effect::new(move |_| {
            let batch = ctx_clone.transport.frame.get();
            if batch.is_empty() {
                return;
            }
            // Take the whole batch, then dispatch: clearing must come before dispatch, dispatch itself retriggers this Effect, and an empty batch returns immediately.
            ctx_clone.transport.frame.set(Vec::new());
            for b in batch {
                // The connection fixes the codec (ADR 0084); a decoded frame is the action list itself — the envelope belongs to the host (ADR 0021 decision 6).
                match ctx_clone.codec.decode::<Vec<Content<Accrete>>>(&b) {
                    Ok(actions) => dispatch_msg(&actions, &ctx_clone),
                    // If a decode failure were silently dropped the symptom would be "ws fine but the view is blank" — it must leave a trace
                    Err(e) => tracing::error!("ws frame decode failed: {e}"),
                }
            }
            // The batch is applied, the page has been told to redraw: only now do the host's observers
            // hear about it (ADR 0047 §4).
            ctx_clone.drain_slots();
        });

        ctx
    }

    /// Register one template definition: the same rule as a `tmpl` action. A body naming an
    /// action goes to the op table (stored as given); a node tree validates at registration.
    /// URL-preloaded templates use this before the first frame, and `tmpl` actions use it too.
    pub fn register_template(&self, def: &content::InfluxTmpl) -> Result<(), String> {
        let params: Vec<&str> = def.params.iter().map(String::as_str).collect();
        if def.data.get("action").is_some() {
            self.op_tmpl
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .register(&def.name, &params, &def.data);
            Ok(())
        } else {
            let body = accrete::json::to_value(&def.data);
            self.tmpl
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .register(&def.name, &params, &body)
        }
    }

    pub async fn send(&self, event: impl AsRef<str>, id: Option<String>, content: Value) {
        let name = event.as_ref();
        // The host's rewriters run before the frame is built (ADR 0047 §5): registered order, `"*"`
        // after any name that matches. `None` means "leave it alone", which is why a rewriter that only
        // wants to look costs nothing. Synchronous by necessity — the frame cannot leave without an
        // answer — but it blocks this frame only, never a render.
        let Some(content) = apply_dests(&self.hooks.dests, name, content) else {
            tracing::warn!(
                "uplink {name:?} dropped: a dest rewriter refused the frame (ADR 0047 §5)"
            );
            return;
        };
        // The boot encodes once, with the page's codec; the transport only moves the bytes (ADR 0040 §1). The
        // uplink word is `dest` (ADR 0023): the transport never renames it, so there is no translation layer left.
        let outflow = content::Outflow {
            dest: name.to_owned(),
            id,
            data: accrete::json::from_value(&content),
        };
        match self.codec.encode(&outflow) {
            Ok(bytes) => self.transport.inner.emit(bytes).await,
            Err(e) => tracing::error!("uplink encode failed: {e}"),
        }
    }

    pub fn set(&self, name: impl AsRef<str>, accrete: Accrete) {
        let name = name.as_ref();
        let value = Arc::new(accrete);
        self.slot_for_data(name).set(Some(value.clone()));
        // The host's observers run after the write and outside it (ADR 0047 §4): a deferred task, so
        // the reactive update above is not waiting on anyone's callback. `"*"` matches every name.
        // Coalesce, do not queue (ADR 0047 §4): the newest value per name is the only one worth
        // delivering, and overwriting a map needs no scheduler — `drain_slots` runs at the end of the
        // pass that consumed the frames, so a host's callback never sits inside the write that caused it.
        if !self.hooks.slots.is_empty() {
            // A pass can outlive its owner: the root was replaced (`create`) or the mount was torn down
            // with frames still in flight. A disposed signal is not an error to shout about — there is
            // nobody left to hear it — so the write is dropped instead of panicking.
            let _ = self.pending.try_update(|pending| {
                pending.insert(name.to_owned(), value);
            });
        }
    }

    /// Deliver what accumulated since the last pass: one callback per name, with its newest value.
    pub fn drain_slots(&self) {
        let Some(taken) = self.pending.try_update(std::mem::take) else {
            return; // disposed: nothing to deliver to
        };
        for (name, value) in taken {
            for (watched, notify) in &self.hooks.slots {
                if watched == "*" || watched == &name {
                    notify(&name, Some(&value));
                }
            }
        }
    }

    /// One way out for every write (ADR 0031 §2): the sink's `scope` decides the
    /// destination, and nothing else does. `local` assigns in this page and
    /// wraps the payload as `Outflow {dest: slot, id?, data}` so a subscriber
    /// cannot tell a remote write from an in-page emit (ADR 0010/0011);
    /// `remote` is the existing upward event; `both` does the two.
    /// False when the sink has no address — the caller keeps its own fallback.
    pub fn emit(&self, sink: &accrete::DestBind, id: Option<String>, payload: Value) -> bool {
        let Some(dest) = sink.name.clone() else {
            return false;
        };
        if sink.scope.local() {
            if sink.merge {
                // ADR 0106: the local half merges the payload object's members into the slot value.
                self.merge_local(&dest, payload.clone());
            } else {
                // No merge: the plane holds the event wrapper and pages read it back with `$.data…`.
                let wrapped = to_value(&content::Outflow {
                    dest: dest.clone(),
                    id: id.clone(),
                    data: accrete::json::from_value(&payload),
                })
                .unwrap_or(Value::Null);
                self.slot_for_value(&dest).set(Some(wrapped));
            }
        }
        if sink.scope.remote() {
            let ctx = self.clone();
            leptos::task::spawn_local(async move {
                ctx.send(dest, id, payload).await;
            });
        }
        true
    }

    /// Get (or create on first use) the list slot of a source. The outer map is read untracked:
    /// subscribing to this slot is enough, and a change in the key set should not disturb the reader.
    /// A fresh slot is empty and **uncast**: a world write that lands before any drawing exists does
    /// not take the area away from the drawing's `children` — that draw splices them in front
    /// (ADR 0067). A whole-table `set` is what casts it without them.
    pub fn slot_for_list(&self, source: &str) -> ListSlot {
        if let Some(s) = self.list.get_untracked().get(source).copied() {
            return s;
        }
        // Built under the root owner: storage lives as long as Ctx, and Effect/render scope rotation cannot dispose it
        let slot = self.owner.with(|| RwSignal::new(ListState::default()));
        let name = source.to_string();
        self.list.update(|m| {
            m.entry(name).or_insert(slot);
        });
        self.list
            .get_untracked()
            .get(source)
            .copied()
            .unwrap_or(slot)
    }

    /// The drawing's side of ADR 0067: cast the container's `children` into the list slot, once.
    ///
    /// Called from a list container's setup — that is its first draw. An uncast slot gets the
    /// defaults in front of whatever rows arrived first (the layout precedes the world, and a
    /// producer may write before the page exists); a cast slot is left alone, which is what lets a
    /// redraw and a page turn keep the rows. A drawing whose `children` count differs from the cast
    /// count warns once per slot name: the rows on screen are another drawing's, or another layout
    /// version's (decision 5).
    pub fn cast_list(
        &self,
        source: &str,
        defaults: impl FnOnce() -> Vec<std::sync::Arc<Accrete>>,
    ) -> ListSlot {
        let slot = self.slot_for_list(source);
        let state = slot.get_untracked();
        if state.cast {
            if state.cast_rows != defaults().len() && slots::first_cast_warning(source) {
                tracing::warn!(
                    "list slot {source:?} was cast carrying {} rows; this drawing declares a different number — the slot's rows win (ADR 0067)",
                    state.cast_rows
                );
            }
            return slot;
        }
        let defaults = defaults();
        let cast_rows = defaults.len();
        let mut rows = defaults;
        let early = std::sync::Arc::unwrap_or_clone(state.rows);
        if !early.is_empty() {
            rows.extend(early);
        }
        slot.set(ListState {
            rows: std::sync::Arc::new(rows),
            cast: true,
            cast_rows,
        });
        slot
    }

    /// Get (or create on first use) the data slot of a source (same semantics as slot_for_list).
    pub fn slot_for_data(&self, source: &str) -> DataSlot {
        if let Some(s) = self.data.get_untracked().get(source).copied() {
            return s;
        }
        let slot = self.owner.with(|| RwSignal::new(None));
        let name = source.to_string();
        self.data.update(|m| {
            m.entry(name).or_insert(slot);
        });
        self.data
            .get_untracked()
            .get(source)
            .copied()
            .unwrap_or(slot)
    }

    /// Get (or create on first use) one value in the `vals` table (ADR 0008, same semantics as
    /// slot_for_data — per-key signal, built under the root owner).
    pub fn slot_for_value(&self, source: &str) -> ValueSlot {
        if let Some(s) = self.vals.get_untracked().get(source).copied() {
            return s;
        }
        let slot = self.owner.with(|| RwSignal::new(None));
        let name = source.to_string();
        self.vals.update(|m| {
            m.entry(name).or_insert(slot);
        });
        self.vals
            .get_untracked()
            .get(source)
            .copied()
            .unwrap_or(slot)
    }

    /// The slot this page's options live in, if the page has any.
    pub fn config_slot(&self) -> Option<String> {
        self.config.get_untracked()
    }

    /// Point the page's options at another slot — `config` in the mount options — or turn them off.
    pub fn set_config_slot(&self, name: Option<String>) {
        self.config.set(name);
    }

    /// One option's effective value: the page's own half first, the far side's after it, decided member by
    /// member (ADR 0031 §1 read through the two ordinary planes). A control that owns `sketch` therefore does
    /// not darken `density`: the far side's members stay readable while the page has not touched them.
    pub fn config_get(&self, member: &str) -> Option<Value> {
        let slot = self.config.get_untracked()?;
        self.config_members(&slot).remove(member)
    }

    /// A sink with `merge: true` (ADR 0106) writes the payload object's members into the root of the
    /// `vals` slot value: siblings are kept and a `null` member removes that key, handing it back to
    /// the far side. A non-object payload replaces the value.
    pub fn merge_local(&self, slot: &str, payload: Value) {
        let sig = self.slot_for_value(slot);
        let merged = merge_into_local(sig.get_untracked(), payload);
        sig.set(Some(merged));
    }

    /// Mirror the option slot onto **this instance's root element** as `data-<member>` (ADR 0038 §3, docs/why-not-json-render.md §5):
    /// one effect for the slot, one attribute per scalar member of the effective value. A member that goes away
    /// takes its attribute with it, and an attribute this never wrote is never touched.
    ///
    /// The root is handed in, not looked up: a page may hold several instances (one per region), and a skin is the
    /// drawing's — writing it to `document.documentElement` made the last region to change options repaint every
    /// other region's drawing. The element is the same one the host mounted into, so `[data-<member>]` scopes the
    /// skin to that region's subtree and its own scrollers.
    pub fn mirror_config(&self, root: web_sys::Element) {
        let ctx = self.clone();
        let written: std::rc::Rc<std::cell::RefCell<std::collections::HashSet<String>>> =
            Default::default();
        Effect::new(move |_| {
            let members = match ctx.config.get() {
                Some(slot) => ctx.config_members(&slot),
                None => Default::default(),
            };
            let mut still: std::collections::HashSet<String> = Default::default();
            for (member, value) in &members {
                let Some(text) = scalar_text(value) else {
                    continue;
                };
                let attr = format!("data-{member}");
                if root.set_attribute(&attr, &text).is_err() {
                    tracing::warn!("mirror_config: cannot set {attr}");
                    continue;
                }
                still.insert(attr);
            }
            let gone: Vec<String> = written
                .borrow()
                .iter()
                .filter(|attr| !still.contains(*attr))
                .cloned()
                .collect();
            for attr in gone {
                root.remove_attribute(&attr).ok();
            }
            *written.borrow_mut() = still;
        });
    }

    /// The effective option object: the far side's members, written over by the page's own.
    fn config_members(&self, slot: &str) -> std::collections::BTreeMap<String, Value> {
        // The far side's object is the slot's PAYLOAD — `source.default` of the node that carries it, which is
        // how every other slot value is carried (ADR 0012: an absent payload is the empty value).
        let remote = self
            .slot_for_data(slot)
            .get()
            .and_then(|node| {
                node.value_source()
                    .and_then(|s| s.default)
                    .map(|v| accrete::json::to_value(&v))
            });
        let local = self.slot_for_value(slot).get();
        merge_members(remote.as_ref(), local.as_ref())
    }
}

/// The effective options: the far side's members, written over by the page's own (ADR 0038 §2 revised).
/// Per member, not per object — a page that chose `sketch` has said nothing about `density`.
fn merge_members(
    remote: Option<&Value>,
    local: Option<&Value>,
) -> std::collections::BTreeMap<String, Value> {
    let mut members = std::collections::BTreeMap::new();
    for src in [remote, local].into_iter().flatten() {
        if let Value::Object(map) = src {
            for (k, v) in map {
                members.insert(k.clone(), v.clone());
            }
        }
    }
    members
}

/// A scalar as an attribute value; an object or an array has no one text, so it is not mirrored.
fn scalar_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Null | Value::Object(_) | Value::Array(_) => None,
        other => Some(other.to_string()),
    }
}

/// The local merge write (ADR 0106): merge an object payload's members into the existing value at
/// the root (a `null` member removes that key, handing it back to the far side); any other payload
/// replaces the value. A fresh slot starts as an empty object when the payload is an object.
fn merge_into_local(existing: Option<Value>, payload: Value) -> Value {
    match payload {
        Value::Object(from) => {
            let mut into = match existing {
                Some(Value::Object(map)) => map,
                _ => Map::new(),
            };
            for (k, v) in from {
                if v.is_null() {
                    into.remove(&k);
                } else {
                    into.insert(k, v);
                }
            }
            Value::Object(into)
        }
        other => other,
    }
}

fn dispatch_msg(actions: &[Content<Accrete>], ctx: &Ctx) {
    // A frame is the action list: there is no message-level `ev`, and so no gate asking "is this frame for me"
    // (ADR 0021 decision 6 — the envelope, along with its ev, belongs to the host). `Influx.slot` is a data slot name,
    // a render-internal address unrelated to the shape of the frame.
    for c in actions {
        dispatch_op(c, ctx, 0);
    }
}

/// The most `stamp` actions one op may nest: a template whose body instantiates itself again
/// would otherwise expand forever.
const MAX_STAMP_DEPTH: usize = 16;

fn parent_prefix(path: &[String]) -> String {
    if path.is_empty() {
        String::new()
    } else {
        let mut p = path.join("/");
        p.push('/');
        p
    }
}

fn under_prefix(id: &str, prefix: &str) -> bool {
    prefix.is_empty() || id.starts_with(prefix)
}

/// Clear browser loaded/pending state for one slot, or a prefix under it (ADR 0116 §7).
fn clear_live_state(ctx: &Ctx, slot: &str, path: Option<&[String]>) {
    let Some(path) = path else {
        ctx.asks.update(|m| m.retain(|k, _| k.0 != slot));
        ctx.loaded.update(|s| s.retain(|k| k.0 != slot));
        return;
    };
    let prefix = parent_prefix(path);
    ctx.asks
        .update(|m| m.retain(|k, _| !(k.0 == slot && under_prefix(&k.1.join("/"), &prefix))));
    ctx.loaded
        .update(|s| s.retain(|k| !(k.0 == slot && under_prefix(&k.1.join("/"), &prefix))));
}

/// Dispatch one operation. A frame-level `stamp` expands into its instances and dispatches them
/// in wire order at this position (ADR 0037, amended 2026-12-21): the expansion is syntactic, the
/// action list simply grows. Every other operation is one match arm.
fn dispatch_op(c: &Content<Accrete>, ctx: &Ctx, depth: usize) {
    match c {
        Content::Stamp(stamp) => {
            if depth >= MAX_STAMP_DEPTH {
                tracing::warn!(
                    "stamp {:?}: expanded deeper than {MAX_STAMP_DEPTH}; dropped",
                    stamp.name
                );
                return;
            }
            let expanded = {
                let defs = ctx
                    .op_tmpl
                    .read()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let mut ops = Vec::with_capacity(stamp.data.len());
                for params in &stamp.data {
                    match defs.instance(&stamp.name, params) {
                        Ok(op) => ops.push(op),
                        Err(e) => tracing::warn!("stamp: {e}"),
                    }
                }
                ops
            };
            for op in &expanded {
                dispatch_op(op, ctx, depth + 1);
            }
        }
        Content::Tmpl(x) => {
            // Node templates still validate at registration (ADR 0037). Op templates are stored
            // as given (ADR 0083) and fail only when a stamp instance expands; a body naming an
            // action goes to the op table, a node tree to the node table (`action` vs `type`).
            if let Err(e) = ctx.register_template(x) {
                tracing::warn!("{e}");
            }
        }
        Content::Create(x) => {
            let mut d = x.data.clone();
            let env = ctx
                .tmpl
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            for w in d.expand(&env) {
                tracing::warn!("{w}");
            }
            tracing::info!("create: layout set, root = {:.100?}", d);
            // Writes to signals inside an Effect are always set/untracked; for tracked reads see the comment above
            ctx.layout.set(d.clone());
            // The page was rebuilt: a host that holds DOM references wants to know (ADR 0047 §3).
            if let Some(announce) = &ctx.hooks.create {
                announce(&d);
            }
        }
        Content::Set(x) => {
            // One action, three forms, decided by the shell (ADR 0067): a node → the data
            // slot, rows → the list slot, nothing at all → the name ends. The closed
            // `SetData` enum keeps the node tree on the typed `Accrete` encoding.
            let Some(data) = x.data.as_ref() else {
                // Clearing resets the slot handles IN PLACE. Dropping the map entries would
                // leave every mounted reader holding a stale signal that never hears the clear
                // (a `shown` panel stayed open) and hand the next write a new handle the reader
                // cannot see (the panel then never reopened). Empty and never-written are one
                // state because the value is the default, not because the handle is gone.
                if let Some(slot) = ctx.list.get_untracked().get(&x.slot).copied() {
                    slot.set(ListState::default());
                }
                if let Some(slot) = ctx.data.get_untracked().get(&x.slot).copied() {
                    slot.set(None);
                }
                if let Some(slot) = ctx.vals.get_untracked().get(&x.slot).copied() {
                    slot.set(None);
                }
                clear_live_state(ctx, &x.slot, None);
                return;
            };
            let env = ctx
                .tmpl
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let SetData::Rows(nodes) = data {
                let nodes = nodes.clone();
                let rows: Vec<std::sync::Arc<Accrete>> = nodes
                    .into_iter()
                    .map(|mut d| {
                        for w in d.expand(&env) {
                            tracing::warn!("{w}");
                        }
                        std::sync::Arc::new(d)
                    })
                    .collect();
                // Duplicate row ids are refused at the boundary, the same rule `append` follows:
                // two rows with one identity would reach the keyed diff and fight over a key.
                let mut seen = std::collections::HashSet::with_capacity(rows.len());
                let mut duplicate = None;
                for row in &rows {
                    if let Some(id) = row.get_id().clone().filter(|s| !s.is_empty())
                        && !seen.insert(id.clone())
                    {
                        duplicate = Some(id);
                        break;
                    }
                }
                if let Some(id) = duplicate {
                    tracing::warn!(
                        "set rejected: slot {:?} would carry two rows with id {:?}",
                        x.slot,
                        id
                    );
                    return;
                }
                if let Some(path) = slots::note_rows(&x.slot, &rows, true) {
                    tracing::error!(
                        "slot cycle {} — the rows would render themselves; set dropped",
                        path.join(" -> ")
                    );
                    return;
                }
                // A whole-table write takes the area: it is cast without the drawing's rows
                // (ADR 0067), so a container meant to hold only the world's rows needs no
                // layout trick — write it once and the default never appears.
                clear_live_state(ctx, &x.slot, None);
                ctx.slot_for_list(&x.slot).set(ListState {
                    rows: std::sync::Arc::new(rows),
                    cast: true,
                    cast_rows: 0,
                });
                return;
            }
            let SetData::Node(node) = data else {
                unreachable!("SetData has only node and rows");
            };
            let mut d = node.clone();
            for w in d.expand(&env) {
                tracing::warn!("{w}");
            }
            // One endpoint of a cycle can appear here (the value references some slot); the other endpoint is written elsewhere.
            // Every write asks once: would this value make rendering loop back to itself.
            if let Some(path) = slots::note(&x.slot, &d, true) {
                tracing::error!(
                    "slot cycle {} — the value would render itself; dropped",
                    path.join(" -> ")
                );
                return;
            }
            // Through `Ctx::set`, the one write that also feeds the host's slots seam
            // (ADR 0047 §4): a direct slot write here left `pending` empty and the seam dead.
            ctx.set(&x.slot, d);
        }
        Content::Append(x) => {
            // One write for one row or for a batch: the verb says add, the shape says how many
            // (ADR 0067). A batch lands contiguously, in wire order, from the same landing spot.
            let env = ctx
                .tmpl
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut rows: Vec<Accrete> = Vec::with_capacity(x.data.len());
            for mut d in x.data.clone() {
                for w in d.expand(&env) {
                    tracing::warn!("{w}");
                }
                rows.push(d);
            }
            if rows.is_empty() {
                // A producer that batched nothing has nothing to add: not an error, and no
                // position to judge (`append` of nothing lands nowhere).
                return;
            }
            // untracked read: dispatch_msg runs inside the Effect that consumes frames,
            // and a tracked read would make the Effect subscribe to slots it writes → self-exciting loop.
            let slot = ctx.slot_for_list(&x.slot);
            let state = slot.get_untracked();
            let mut list = std::sync::Arc::unwrap_or_clone(state.rows);
            // Row identity lives in the data (ADR 0005: `data.id`); an empty-string id = a positional row
            // (no identity, may be appended repeatedly), matching the DSL's no-id convention.
            // Uniqueness is guarded at the boundary for the batch too: a duplicate against the list, or
            // two of one id inside the batch, keyed the diff the same way it would for two appends.
            let mut seen = std::collections::HashSet::with_capacity(rows.len());
            let mut duplicate = None;
            for row in &rows {
                if let Some(id) = row.get_id().clone().filter(|s| !s.is_empty())
                    && (list
                        .iter()
                        .any(|i| i.get_id().as_deref() == Some(id.as_str()))
                        || !seen.insert(id.clone()))
                {
                    duplicate = Some(id);
                    break;
                }
            }
            if let Some(id) = duplicate {
                tracing::warn!(
                    "append rejected: event {:?} would carry two rows with id {:?}",
                    x.slot,
                    id
                );
                return;
            }
            // Landing spot: 0 = the end; a positive number counts inward from the end (+1 = before the last one); a negative one counts inward from the head
            // (-1 = the head). Out of range is refused and counted — clamping would put the row where the caller did not ask.
            let Some(spot) = content::append_index(list.len(), x.position) else {
                tracing::warn!(
                    "append rejected: event {:?} has {} rows, position {} is out of range",
                    x.slot,
                    list.len(),
                    x.position
                );
                return;
            };
            let prefix = parent_prefix(&x.path);
            if !prefix.is_empty() {
                for row in &rows {
                    let id = row.get_id();
                    if !id.as_deref().is_some_and(|id| under_prefix(id, &prefix)) {
                        tracing::warn!(
                            "append rejected: row id {:?} is not under parent path {:?}",
                            id,
                            x.path
                        );
                        return;
                    }
                }
            }
            let rows: Vec<std::sync::Arc<Accrete>> =
                rows.into_iter().map(std::sync::Arc::new).collect();
            if let Some(path) = slots::note_rows(&x.slot, &rows, false) {
                tracing::error!(
                    "slot cycle {} — the rows would render themselves; append dropped",
                    path.join(" -> ")
                );
                return;
            }
            let at = if prefix.is_empty() {
                spot
            } else {
                let idxs: Vec<usize> = list
                    .iter()
                    .enumerate()
                    .filter_map(|(i, r)| r.get_id().as_deref().filter(|id| under_prefix(id, &prefix)).map(|_| i))
                    .collect();
                if idxs.is_empty() {
                    list.len()
                } else if spot >= idxs.len() {
                    idxs[idxs.len() - 1] + 1
                } else {
                    idxs[spot]
                }
            };
            let _ = spot;
            list.splice(at..at, rows);
            slot.update(|s| s.rows = std::sync::Arc::new(list));
        }
        Content::Fill(x) => {
            let key = (x.slot.clone(), x.path.clone());
            if let Some(token) = &x.token {
                let current = ctx.asks.get_untracked().get(&key).cloned();
                if current.as_deref() != Some(token.as_str()) {
                    tracing::warn!(
                        "fill ignored: stale token {token:?} for slot {:?} path {:?}",
                        x.slot,
                        x.path
                    );
                    return;
                }
            }
            let env = ctx
                .tmpl
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut rows: Vec<Accrete> = Vec::with_capacity(x.data.len());
            for mut d in x.data.clone() {
                for w in d.expand(&env) {
                    tracing::warn!("{w}");
                }
                rows.push(d);
            }
            let prefix = parent_prefix(&x.path);
            let mut seen = std::collections::HashSet::with_capacity(rows.len());
            for row in &rows {
                let id = row.get_id();
                let ok = if prefix.is_empty() {
                    id.as_deref().is_none_or(|id| id.is_empty()) || id.is_some()
                } else {
                    id.as_deref().is_some_and(|id| under_prefix(id, &prefix))
                };
                if !ok {
                    tracing::warn!(
                        "fill rejected: row id {:?} is not under parent path {:?}",
                        id,
                        x.path
                    );
                    return;
                }
                if let Some(id) = id.clone().filter(|s| !s.is_empty())
                    && !seen.insert(id.clone())
                {
                    tracing::warn!("fill rejected: duplicate row id {id:?}");
                    return;
                }
            }
            let rows: Vec<Arc<Accrete>> = rows.into_iter().map(Arc::new).collect();
            let slot = ctx.slot_for_list(&x.slot);
            let state = slot.get_untracked();
            let list = std::sync::Arc::unwrap_or_clone(state.rows);
            let mut out: Vec<Arc<Accrete>> = Vec::with_capacity(list.len() + rows.len());
            let mut inserted = false;
            for row in list {
                let is_under = row
                    .get_id()
                    .as_deref()
                    .is_some_and(|id| under_prefix(id, &prefix));
                if is_under {
                    if !inserted {
                        out.extend(rows.iter().cloned());
                        inserted = true;
                    }
                } else {
                    out.push(row);
                }
            }
            if !inserted {
                out.extend(rows);
            }
            slot.update(|s| s.rows = Arc::new(out));
            ctx.loaded.update(|s| {
                s.insert(key.clone());
            });
            if x.token.is_some() {
                ctx.asks.update(|m| {
                    m.remove(&key);
                });
            }
        }
        Content::Remove(x) => {
            if !x.path.is_empty() && !under_prefix(&x.id, &parent_prefix(&x.path)) {
                tracing::warn!(
                    "remove rejected: row id {:?} is not under parent path {:?}",
                    x.id,
                    x.path
                );
                return;
            }
            let slot = ctx.slot_for_list(&x.slot);
            let state = slot.get_untracked();
            let mut list = std::sync::Arc::unwrap_or_clone(state.rows);
            let before = list.len();
            list.retain(|i| i.get_id().as_deref() != Some(x.id.as_str()));
            clear_live_state(ctx, &x.slot, Some(&x.path));
            if list.len() != before {
                slot.update(|s| s.rows = Arc::new(list));
            } else {
                tracing::warn!("remove: slot {:?} has no row id {:?}", x.slot, x.id);
            }
        }
        Content::Move(x) => {
            if !x.path.is_empty() && !under_prefix(&x.id, &parent_prefix(&x.path)) {
                tracing::warn!(
                    "move rejected: row id {:?} is not under parent path {:?}",
                    x.id,
                    x.path
                );
                return;
            }
            let slot = ctx.slot_for_list(&x.slot);
            let state = slot.get_untracked();
            let mut list = std::sync::Arc::unwrap_or_clone(state.rows);
            // The row has to be there: `move` reorders, it never inserts (ADR 0005). A miss is
            // refused and counted, the same boundary `append` draws against a duplicate id.
            let Some(from) = list
                .iter()
                .position(|i| i.get_id().as_deref() == Some(x.id.as_str()))
            else {
                tracing::warn!("move rejected: slot {:?} has no row id {:?}", x.slot, x.id);
                return;
            };
            let prefix = parent_prefix(&x.path);
            if !prefix.is_empty() {
                // Reorder only among siblings under the parent prefix; other rows stay untouched.
                let idxs: Vec<usize> = list
                    .iter()
                    .enumerate()
                    .filter_map(|(i, r)| r.get_id().as_deref().filter(|id| under_prefix(id, &prefix)).map(|_| i))
                    .collect();
                let Some(local_from) = idxs
                    .iter()
                    .position(|&i| list[i].get_id().as_deref() == Some(x.id.as_str()))
                else {
                    return;
                };
                let Some(local_spot) = content::move_index(idxs.len(), x.position) else {
                    tracing::warn!(
                        "move rejected: slot {:?} path {:?} has {} rows, position {} is out of range",
                        x.slot,
                        x.path,
                        idxs.len(),
                        x.position
                    );
                    return;
                };
                if local_from == local_spot {
                    return;
                }
                let mut order: Vec<usize> = (0..idxs.len()).collect();
                let lifted = order.remove(local_from);
                order.insert(local_spot, lifted);
                let rebuilt: Vec<Arc<Accrete>> = idxs.iter().map(|&i| list[i].clone()).collect();
                let reordered: Vec<Arc<Accrete>> = order.iter().map(|&i| rebuilt[i].clone()).collect();
                for (k, &i) in idxs.iter().enumerate() {
                    list[i] = reordered[k].clone();
                }
                slot.update(|s| s.rows = Arc::new(list));
                return;
            }
            // The count is taken with the row lifted, so the domain is one narrower than append's.
            let Some(spot) = content::move_index(list.len(), x.position) else {
                tracing::warn!(
                    "move rejected: slot {:?} has {} rows, position {} is out of range",
                    x.slot,
                    list.len(),
                    x.position
                );
                return;
            };
            // Landing back where it started is not a change: writing the slot would rebuild the
            // list's view for nothing.
            if spot == from {
                return;
            }
            // No new node joins the list, so no cycle can close: the row was already rendered here.
            let typing = typing();
            let row = list.remove(from);
            list.insert(spot, row);
            slot.update(|s| s.rows = Arc::new(list));
            // The row's node is reused (the list is keyed), but a DOM move still takes the node
            // out and puts it back, and a focused element that leaves the document is blurred.
            resume(typing);
        }
        Content::Patch(x) => {
            // Plane routing (ADR 0005): "" = the layout root; an id set = a list row;
            // anything else = a named data slot.
            let result = if x.slot.is_empty() {
                let mut d = ctx.layout.get_untracked();
                let r = apply_patch(&mut d, x);
                // Write back to the layout signal, otherwise the reactive root (lib.rs tracked get) never rebuilds
                if r.is_ok() {
                    // A patch can plant a stamp; expand before write-back (M12).
                    expand_warn(&mut d, &ctx.tmpl);
                    ctx.layout.set(d);
                }
                r
            } else if let Some(id) = &x.id {
                let slot = ctx.slot_for_list(&x.slot);
                let mut list = std::sync::Arc::unwrap_or_clone(slot.get_untracked().rows);
                let r = match list
                    .iter_mut()
                    .find(|i| i.get_id().as_deref() == Some(id.as_str()))
                {
                    // Rows are shared: change in place when exclusive, clone just this row when someone else still holds it.
                    Some(row) => {
                        let row = std::sync::Arc::make_mut(row);
                        let r = apply_patch(row, x);
                        if r.is_ok() {
                            expand_warn(row, &ctx.tmpl);
                        }
                        r
                    }
                    None => Err(format!("no row {id:?} in {:?}", x.slot)),
                };
                if r.is_ok() {
                    slot.update(|s| s.rows = Arc::new(list));
                }
                r
            } else {
                let slot = ctx.slot_for_data(&x.slot);
                match slot.get_untracked().map(std::sync::Arc::unwrap_or_clone) {
                    Some(mut d) => {
                        let r = apply_patch(&mut d, x);
                        if r.is_err() {
                            r
                        } else {
                            // A patch can plant a stamp: expand it before the cycle check and the
                            // write, or it renders as an empty div (M12).
                            expand_warn(&mut d, &ctx.tmpl);
                            if let Some(path) = slots::note(&x.slot, &d, true) {
                                // A patch changes the slot's references too: run the same write-time
                                // cycle check a `set` runs (M13b). Otherwise a patch installing a
                                // self-referencing source is only caught at render depth 64.
                                Err(format!("would close a cycle: {}", path.join(" -> ")))
                            } else {
                                // Same seam as `set`: the patched value reaches the host's observer.
                                ctx.set(&x.slot, d);
                                Ok(())
                            }
                        }
                    }
                    None => Err(format!("no data slot {:?}", x.slot)),
                }
            };
            if let Err(e) = result {
                // A miss is a legitimate degradation (a patch may arrive before its create); warn keeps it observable.
                tracing::warn!("patch {x:?} skipped: {e}");
            }
        }
        Content::Empty => {}
    }
}

/// What the user was typing in, if anything: the element and where the caret was. A list move keeps
/// a row's node but still moves it in the DOM, so the caret has to be put back by hand.
struct Typing {
    el: web_sys::Element,
    caret: Option<(Option<u32>, Option<u32>)>,
}

fn typing() -> Option<Typing> {
    let el = web_sys::window()?.document()?.active_element()?;
    // Nobody is typing: the document's own body is what a page with no focus reports, and taking it
    // back on the way out would steal the next click.
    if el.tag_name() == "BODY" {
        return None;
    }
    let caret = if let Some(i) = el.dyn_ref::<web_sys::HtmlInputElement>() {
        Some((
            i.selection_start().ok().flatten(),
            i.selection_end().ok().flatten(),
        ))
    } else {
        el.dyn_ref::<web_sys::HtmlTextAreaElement>().map(|t| {
            (
                t.selection_start().ok().flatten(),
                t.selection_end().ok().flatten(),
            )
        })
    };
    Some(Typing { el, caret })
}

/// Put the caret back after the move has been drawn, and only if nothing else took the focus in the
/// meantime — a user who clicked elsewhere while the frame was in flight is not to be dragged back.
fn resume(typing: Option<Typing>) {
    let Some(t) = typing else { return };
    let restore = Closure::once_into_js(move || {
        let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
            return;
        };
        let focused = doc.active_element();
        let free = match &focused {
            None => true,
            Some(el) => {
                el.tag_name() == "BODY" || !el.is_connected() || focused.as_ref() == Some(&t.el)
            }
        };
        if !free || !t.el.is_connected() {
            return;
        }
        if let Some(h) = t.el.dyn_ref::<web_sys::HtmlElement>() {
            let _ = h.focus();
        }
        if let Some((Some(start), Some(end))) = t.caret {
            if let Some(i) = t.el.dyn_ref::<web_sys::HtmlInputElement>() {
                let _ = i.set_selection_range(start, end);
            } else if let Some(x) = t.el.dyn_ref::<web_sys::HtmlTextAreaElement>() {
                let _ = x.set_selection_range(start, end);
            }
        }
    });
    if let Some(w) = web_sys::window() {
        let _ = w.request_animation_frame(restore.unchecked_ref());
    }
}

/// Route a patch's op onto the target Accrete node (Value-domain addressing).
fn apply_patch(target: &mut Accrete, p: &content::PatchOp) -> Result<(), String> {
    let value = accrete::json::to_value(&p.value);
    match p.op {
        PatchKind::Replace => target.replace_at(&p.path, value),
        PatchKind::Append => target.append_at(&p.path, value),
    }
}

/// Expand any `$stamp` nodes a patch planted, before the value is written or rendered (ADR 0037).
/// An unexpanded stamp renders as an empty div with no warn.
fn expand_warn(d: &mut Accrete, tmpl: &StampTable) {
    let env = tmpl
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for w in d.expand(&env) {
        tracing::warn!("{w}");
    }
}

/// Slot references, and the cycle they would close.
///
/// A slot's value that renders a node reading slot T gives the edge S → T. If the graph has a
/// cycle, rendering never finishes: S draws T, T draws back to S, and the wasm stack dies somewhere
/// unrelated (measured: `RangeError: Maximum call stack size exceeded` reported inside a navbar,
/// while the loop was `pages` → `island:x` → `pages`).
///
/// The check is here, at the WRITE, on data alone. It cannot live in the render functions: the loop
/// was measured entering each view closure at depth 1, one after another — never nested — so no
/// render-time stack (depth counter, in-flight set) can see it.
mod slots {
    use accrete::{Accrete, AccreteOps};
    use std::cell::RefCell;
    use std::collections::{HashMap, HashSet};

    thread_local! {
        static REFS: RefCell<HashMap<String, HashSet<String>>> = RefCell::new(HashMap::new());
        /// Reused across calls: the walk allocates nothing beyond this set.
        static SCRATCH: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
        /// Slot names whose cast mismatch has been reported once (ADR 0067 decision 5): one
        /// warning per name, not one per frame.
        static WARNED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    }

    /// True the first time a slot name's cast mismatch is seen. A redraw repeats the same mismatch
    /// every pass, so the warning is deduped here rather than left to the log reader.
    pub fn first_cast_warning(slot: &str) -> bool {
        WARNED.with(|w| w.borrow_mut().insert(slot.to_string()))
    }

    /// Every slot a value reads, walked directly over the tree — no serialising, no intermediate
    /// shape. `borrow_children` is the trait method every variant answers, so this stays correct
    /// when a variant is added.
    fn collect(accrete: &Accrete, out: &mut HashSet<String>) {
        // Both channels address a slot; which plane it lives in does not matter
        // to the cycle check, only that the read follows the slot.
        if let Some(slot) = accrete.value_source().and_then(|b| b.name) {
            out.insert(slot);
        }
        if let Some(dest) = accrete.value_sink().and_then(|b| b.name) {
            out.insert(dest);
        }
        if let Accrete::frame(f) = accrete
            && let Some(h) = f.head.as_deref()
        {
            collect(h, out);
        }
        if let Some(children) = accrete.borrow_children() {
            for c in children {
                collect(c, out);
            }
        }
    }

    /// Records what `slot` will reference and returns the cycle that would close, if any.
    /// `replacing` = a `set` replaces the contents; otherwise the references are added to them.
    ///
    /// Cost on the hot path is one walk of the value with no allocation beyond a reused set; a value
    /// that reads nothing (a text row, most data frames) returns here without touching the graph.
    pub fn note(slot: &str, accrete: &Accrete, replacing: bool) -> Option<Vec<String>> {
        SCRATCH.with(|s| {
            let mut refs = s.borrow_mut();
            refs.clear();
            collect(accrete, &mut refs);
            if refs.is_empty() {
                // Reads nothing: this value cannot be part of a cycle, and the graph is untouched.
                return None;
            }
            record(slot, &refs, replacing)
        })
    }

    /// The same check for a list written whole (`rows`, ADR 0067): every row's references land in
    /// one set, and the write replaces what the slot referenced before.
    pub fn note_rows(
        slot: &str,
        rows: &[std::sync::Arc<Accrete>],
        replacing: bool,
    ) -> Option<Vec<String>> {
        SCRATCH.with(|s| {
            let mut refs = s.borrow_mut();
            refs.clear();
            for row in rows {
                collect(row, &mut refs);
            }
            if refs.is_empty() {
                return None;
            }
            record(slot, &refs, replacing)
        })
    }

    /// The one place the graph is written: the slot's reference set becomes `refs` (or gains them),
    /// and the cycle that would close is returned and rolled back.
    fn record(slot: &str, refs: &HashSet<String>, replacing: bool) -> Option<Vec<String>> {
        REFS.with(|r| {
            let mut graph = r.borrow_mut();
            let previous = graph.get(slot).cloned();
            if replacing {
                graph.insert(slot.to_string(), refs.clone());
            } else {
                graph
                    .entry(slot.to_string())
                    .or_default()
                    .extend(refs.iter().cloned());
            }
            let mut path = vec![slot.to_string()];
            let mut seen = HashSet::from([slot.to_string()]);
            if walk(&graph, slot, slot, &mut path, &mut seen) {
                // Roll the edit back: a refused write must not leave an edge behind, or a later
                // valid write is refused as a cycle the data does not contain (M13).
                match previous {
                    Some(previous) => {
                        graph.insert(slot.to_string(), previous);
                    }
                    None => {
                        graph.remove(slot);
                    }
                }
                Some(path)
            } else {
                None
            }
        })
    }

    fn walk(
        graph: &HashMap<String, HashSet<String>>,
        from: &str,
        target: &str,
        path: &mut Vec<String>,
        seen: &mut HashSet<String>,
    ) -> bool {
        let Some(next) = graph.get(from) else {
            return false;
        };
        for n in next {
            if n == target {
                path.push(n.clone());
                return true;
            }
            if !seen.insert(n.clone()) {
                continue;
            }
            path.push(n.clone());
            if walk(graph, n, target, path, seen) {
                return true;
            }
            path.pop();
        }
        false
    }
}

/// Render depth guard (recursive rendering in wasm eats the stack; the symptom is `memory access out of bounds` or
/// `Maximum call stack size exceeded` — the crash lands in malloc or `Option<String>::clone`,
/// dozens of frames away from the real recursion point, and looks like a memory bug).
///
/// Once some data can render itself (a value in a slot holds a node bound to that same slot again), the crash is a certainty,
/// and after wasm dies the **whole page** stops responding, not just one region. So depth is capped here: when the limit is exceeded,
/// log one line naming which node and which id, then render as empty — one bad node should not take the whole page with it.
const MAX_RENDER_DEPTH: usize = 64;

thread_local! {
    static RENDER_DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct DepthGuard;

impl Drop for DepthGuard {
    fn drop(&mut self) {
        RENDER_DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
    }
}

/// Render an accrete into a view (for external triggers).
pub fn render_accrete(ctx: &Ctx, accrete: &Accrete) -> AnyView {
    let depth = RENDER_DEPTH.with(|d| {
        let v = d.get() + 1;
        d.set(v);
        v
    });
    if depth > MAX_RENDER_DEPTH {
        RENDER_DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
        tracing::error!(
            "render depth {} exceeded at {} (id {:?}) — this node renders itself; drawing nothing",
            MAX_RENDER_DEPTH,
            accrete.get_type(),
            accrete.get_id()
        );
        return ().into_any();
    }
    let _guard = DepthGuard;
    dispatch(accrete, ctx)
}

/// Render a group of child accretes.
pub fn render_children(ctx: &Ctx, subs: &[Accrete]) -> Vec<AnyView> {
    subs.iter().map(|b| render_accrete(ctx, b)).collect()
}

#[cfg(test)]
mod config_tests {
    use super::{merge_into_local, merge_members, scalar_text};
    use serde_json::{Value, json};

    /// One control owns one member; the far side keeps the members the page never touched.
    #[test]
    fn local_members_win_one_at_a_time() {
        let remote = json!({"sketch": false, "density": "compact"});
        let local = json!({"sketch": true});
        let members = merge_members(Some(&remote), Some(&local));
        assert_eq!(members["sketch"], json!(true));
        assert_eq!(
            members["density"],
            json!("compact"),
            "an untouched member is still the far side's"
        );
    }

    #[test]
    fn a_page_that_chose_nothing_reads_the_far_side() {
        let remote = json!({"sketch": true});
        assert_eq!(merge_members(Some(&remote), None)["sketch"], json!(true));
        assert!(merge_members(None, None).is_empty());
    }

    /// The write a control makes is a merge: `{sketch: true}` written after `{density: ...}` adds a member,
    /// it does not replace the object.
    #[test]
    fn a_merge_write_adds_members_at_the_root() {
        let merged = merge_into_local(Some(json!({"density": "compact"})), json!({"sketch": true}));
        assert_eq!(merged, json!({"density": "compact", "sketch": true}));
    }

    #[test]
    fn a_null_member_drops_the_pages_choice() {
        let merged =
            merge_into_local(Some(json!({"sketch": true, "density": "compact"})), json!({"sketch": null}));
        assert_eq!(
            merged,
            json!({"density": "compact"}),
            "the far side decides that member again"
        );
    }

    #[test]
    fn a_scalar_write_replaces_the_value() {
        assert_eq!(
            merge_into_local(Some(json!({"a": 1})), json!("plain")),
            json!("plain")
        );
    }

    #[test]
    fn a_merge_into_an_empty_slot_starts_an_object() {
        assert_eq!(merge_into_local(None, json!({"sketch": true})), json!({"sketch": true}));
    }

    /// A CSS attribute is one text: a bool or a number has one, an object does not.
    #[test]
    fn only_scalars_are_mirrored() {
        assert_eq!(scalar_text(&json!(true)).as_deref(), Some("true"));
        assert_eq!(scalar_text(&json!("chalk")).as_deref(), Some("chalk"));
        assert_eq!(scalar_text(&json!(3)), Some("3".to_string()));
        assert_eq!(scalar_text(&json!({"a": 1})), None);
        assert_eq!(scalar_text(&Value::Null), None);
    }
}

#[cfg(test)]
mod slots_seam_tests {
    use super::{
        Ctx, DestRewrite, DestRewriter, Hooks, LeptosTransport, ListState, SlotObserver,
        apply_dests, dispatch_msg,
    };
    use accrete::{Accrete, AccreteOps};
    use content::codec::ActiveCodec;
    use content::{AppendOp, Content, PatchKind, PatchOp, SetData, SetOp};
    use leptos::prelude::*;
    use serde_json::{Value, json};
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use transport::Transport;

    struct StubTransport;
    impl Transport for StubTransport {
        fn emit(&self, _: Vec<u8>) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()>>> {
            Box::pin(async {})
        }
        fn on(&self) -> futures::stream::LocalBoxStream<'static, Vec<u8>> {
            Box::pin(futures::stream::empty())
        }
    }

    fn text_node() -> Accrete {
        serde_json::from_value(serde_json::json!({"type":"text","slot": {"value": {"default":"hi"}}}))
            .unwrap()
    }

    /// A `set` carrying one node or a list of them: the wire is JSON, so a node goes through its own
    /// shape (ADR 0067).
    fn set(slot: &str, data: serde_json::Value) -> Content<Accrete> {
        let data: SetData<Accrete> = serde_json::from_value(data).unwrap();
        Content::Set(SetOp {
            slot: slot.to_string(),
            data: Some(data),
        })
    }

    fn set_node(slot: &str, node: Accrete) -> Content<Accrete> {
        Content::Set(SetOp {
            slot: slot.to_string(),
            data: Some(SetData::Node(node)),
        })
    }

    /// An `append` carrying one row or a batch: the verb says *add*, the payload's shape says how
    /// many (ADR 0067).
    fn append(slot: &str, position: i64, rows: Vec<serde_json::Value>) -> Content<Accrete> {
        Content::Append(AppendOp {
            slot: slot.to_string(),
            path: Vec::new(),
            position,
            data: rows
                .into_iter()
                .map(|r| serde_json::from_value(r).unwrap())
                .collect(),
        })
    }

    fn ids(ctx: &Ctx, slot: &str) -> Vec<String> {
        ctx.slot_for_list(slot)
            .get_untracked()
            .rows
            .iter()
            .map(|r| r.get_id().clone().unwrap_or_default())
            .collect()
    }

    /// A Ctx with no hooks and an empty layout — the cast tests need nothing more.
    fn bare_ctx() -> Ctx {
        Ctx {
            transport: LeptosTransport {
                inner: send_wrapper::SendWrapper::new(std::rc::Rc::new(StubTransport)),
                frame: RwSignal::new(Vec::new()),
            },
            codec: ActiveCodec::Json,
            layout: RwSignal::new(Accrete::text(Default::default())),
            data: RwSignal::new(HashMap::new()),
            list: RwSignal::new(HashMap::new()),
            vals: RwSignal::new(HashMap::new()),
            config: RwSignal::new(None),
            drag: RwSignal::new(None),
            owner: Owner::current().unwrap(),
            loom: None,
            hooks: Hooks::default(),
            tmpl: Default::default(),
            op_tmpl: Default::default(),
            pending: RwSignal::new(HashMap::new()),
            asks: RwSignal::new(HashMap::new()),
            loaded: RwSignal::new(std::collections::HashSet::new()),
        }
    }

    /// The rows a drawing hands over at its first draw: one per `children`.
    fn defaults(n: usize) -> Vec<Arc<Accrete>> {
        (0..n)
            .map(|i| {
                Arc::new(
                    serde_json::from_value(serde_json::json!({
                        "type": "text",
                        "id": format!("d{i}"),
                        "slot": {"value": {"default": format!("default {i}")}},
                    }))
                    .unwrap(),
                )
            })
            .collect()
    }

    /// ADR 0067 decision 2/6: a list container casts its `children` into the slot on its first draw,
    /// once. A redraw with the same drawing writes nothing; another drawing on the same name loses to
    /// the rows already there (decision 5).
    #[test]
    fn a_list_container_casts_its_children_once() {
        let owner = Owner::new();
        owner.with(|| {
            let ctx = bare_ctx();
            ctx.cast_list("rows", || defaults(2));
            assert_eq!(
                ids(&ctx, "rows"),
                ["d0", "d1"],
                "the drawing's rows are the list, in the drawing's order"
            );
            assert!(ctx.slot_for_list("rows").get_untracked().cast);

            ctx.cast_list("rows", || defaults(2));
            assert_eq!(ids(&ctx, "rows").len(), 2, "a redraw casts nothing new");

            ctx.cast_list("rows", || defaults(3));
            assert_eq!(
                ids(&ctx, "rows").len(),
                2,
                "a second drawing on a cast name does not add its rows"
            );
        });
    }

    /// The default comes first and the world's rows after it: an `append` that arrives before the
    /// draw is spliced in behind the cast rows, which is what makes "static head + incremental tail"
    /// work with one action (ADR 0067 decision 2).
    #[test]
    fn an_append_before_the_draw_lands_after_the_cast() {
        let owner = Owner::new();
        owner.with(|| {
            let ctx = bare_ctx();
            dispatch_msg(
                &[append(
                    "rows",
                    0,
                    vec![serde_json::json!({"type": "text", "id": "w0"})],
                )],
                &ctx,
            );
            assert_eq!(
                ids(&ctx, "rows"),
                ["w0"],
                "the world's row is there, uncast"
            );
            assert!(!ctx.slot_for_list("rows").get_untracked().cast);

            ctx.cast_list("rows", || defaults(2));
            assert_eq!(
                ids(&ctx, "rows"),
                ["d0", "d1", "w0"],
                "the drawing's rows go in front of rows that arrived first"
            );
        });
    }

    /// A whole-table `set` takes the area: the drawing's rows never appear, and a later cast is a
    /// no-op — the container meant to hold only the world's rows needs no layout trick.
    #[test]
    fn a_whole_table_set_takes_the_area() {
        let owner = Owner::new();
        owner.with(|| {
            let ctx = bare_ctx();
            dispatch_msg(
                &[set(
                    "rows",
                    serde_json::json!([{"type": "text", "id": "w0"}]),
                )],
                &ctx,
            );
            assert!(ctx.slot_for_list("rows").get_untracked().cast);

            ctx.cast_list("rows", || defaults(2));
            assert_eq!(
                ids(&ctx, "rows"),
                ["w0"],
                "a `set` cast the slot without the drawing's rows"
            );
        });
    }

    /// `set` with no data returns the area to the drawing, which casts again at its next draw; `set`
    /// with `[]` keeps it and draws nothing (ADR 0067 decision 4).
    #[test]
    fn the_area_comes_back_only_through_the_empty_set() {
        let owner = Owner::new();
        owner.with(|| {
            let ctx = bare_ctx();
            ctx.cast_list("rows", || defaults(1));
            dispatch_msg(&[set("rows", serde_json::json!([]))], &ctx);
            ctx.cast_list("rows", || defaults(1));
            assert!(
                ctx.slot_for_list("rows").get_untracked().rows.is_empty(),
                "`[]` is the world's empty area: the defaults do not return"
            );

            dispatch_msg(
                &[Content::Set(SetOp {
                    slot: "rows".to_string(),
                    data: None,
                })],
                &ctx,
            );
            ctx.cast_list("rows", || defaults(2));
            assert_eq!(
                ids(&ctx, "rows"),
                ["d0", "d1"],
                "the empty form uncast the slot, so the next draw casts again"
            );
        });
    }

    /// A remote `set` lands in a data slot; the host's slots observer must hear it after the drain
    /// (ADR 0047 §4). The dispatch write used to bypass `Ctx::set`, the only pending writer, so the
    /// seam was dead for every remote write.
    #[test]
    fn a_remote_set_reaches_the_slots_seam() {
        let owner = Owner::new();
        owner.with(|| {
            let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
            let sink = seen.clone();
            let observer: SlotObserver = Arc::new(move |name, _val| {
                sink.lock().unwrap().push(name.to_string());
            });
            let ctx = Ctx {
                transport: LeptosTransport {
                    inner: send_wrapper::SendWrapper::new(std::rc::Rc::new(StubTransport)),
                    frame: RwSignal::new(Vec::new()),
                },
                codec: ActiveCodec::Json,
                layout: RwSignal::new(Accrete::text(Default::default())),
                data: RwSignal::new(HashMap::new()),
                list: RwSignal::new(HashMap::new()),
                vals: RwSignal::new(HashMap::new()),
                config: RwSignal::new(None),
                drag: RwSignal::new(None),
                owner: Owner::current().unwrap(),
                loom: None,
                hooks: Hooks {
                    slots: vec![("chat".to_string(), observer)],
                    ..Default::default()
                },
                tmpl: Default::default(),
                op_tmpl: Default::default(),
                pending: RwSignal::new(HashMap::new()),
            asks: RwSignal::new(HashMap::new()),
            loaded: RwSignal::new(std::collections::HashSet::new()),
            };
            dispatch_msg(&[set_node("chat", text_node())], &ctx);
            ctx.drain_slots();
            let names = seen.lock().unwrap();
            assert_eq!(
                names.as_slice(),
                ["chat"],
                "a remote set must reach the host's slots seam"
            );
        });
    }

    /// The venue's field patch (the frame lowering's first half) addresses a node INSIDE the layout
    /// tree by JSON Pointer: `slot == ""` is the layout root, and the pointer walks its wire shape.
    /// The SDK emits exactly this shape when a signal it read changes, so this is the seam that has
    /// to hold — otherwise a fine-grained update is just a well-formed op nobody can apply.
    #[test]
    fn a_field_patch_rewrites_one_value_inside_the_layout() {
        let owner = Owner::new();
        owner.with(|| {
            let layout: Accrete = serde_json::from_value(serde_json::json!({
                "type": "frame",
                "children": [{"type": "text", "slot": {"value": {"default": "a"}}}]
            }))
            .unwrap();
            let ctx = Ctx {
                transport: LeptosTransport {
                    inner: send_wrapper::SendWrapper::new(std::rc::Rc::new(StubTransport)),
                    frame: RwSignal::new(Vec::new()),
                },
                codec: ActiveCodec::Json,
                layout: RwSignal::new(layout),
                data: RwSignal::new(HashMap::new()),
                list: RwSignal::new(HashMap::new()),
                vals: RwSignal::new(HashMap::new()),
                config: RwSignal::new(None),
                drag: RwSignal::new(None),
                owner: Owner::current().unwrap(),
                loom: None,
                hooks: Hooks::default(),
                tmpl: Default::default(),
                op_tmpl: Default::default(),
                pending: RwSignal::new(HashMap::new()),
            asks: RwSignal::new(HashMap::new()),
            loaded: RwSignal::new(std::collections::HashSet::new()),
            };
            dispatch_msg(
                &[Content::Patch(PatchOp {
                    slot: String::new(),
                    id: None,
                    path: "/children/0/slot/value/default".to_string(),
                    op: PatchKind::Replace,
                    value: accrete::Value::Str("b".into()),
                })],
                &ctx,
            );
            let wire = serde_json::to_value(ctx.layout.get_untracked()).unwrap();
            assert_eq!(
                wire["children"][0]["slot"]["value"]["default"], "b",
                "one value changed, the node stayed: {wire}"
            );
        });
    }

    /// A slot's life is the drawing that asked for it: the empty form of `set` takes the name out of
    /// every table, so a redrawn page does not keep one slot per navigation for the life of the
    /// session — and the drawing's default shows again, because empty is empty (ADR 0067).
    #[test]
    fn an_empty_set_ends_a_slots_life() {
        let owner = Owner::new();
        owner.with(|| {
            let ctx = Ctx {
                transport: LeptosTransport {
                    inner: send_wrapper::SendWrapper::new(std::rc::Rc::new(StubTransport)),
                    frame: RwSignal::new(Vec::new()),
                },
                codec: ActiveCodec::Json,
                layout: RwSignal::new(Accrete::text(Default::default())),
                data: RwSignal::new(HashMap::new()),
                list: RwSignal::new(HashMap::new()),
                vals: RwSignal::new(HashMap::new()),
                config: RwSignal::new(None),
                drag: RwSignal::new(None),
                owner: Owner::current().unwrap(),
                loom: None,
                hooks: Hooks::default(),
                tmpl: Default::default(),
                op_tmpl: Default::default(),
                pending: RwSignal::new(HashMap::new()),
            asks: RwSignal::new(HashMap::new()),
            loaded: RwSignal::new(std::collections::HashSet::new()),
            };
            ctx.slot_for_list("rows").set(ListState {
                rows: Arc::new(vec![Arc::new(text_node())]),
                cast: true,
                cast_rows: 0,
            });
            assert_eq!(ctx.slot_for_list("rows").get_untracked().rows.len(), 1);

            let before = ctx.slot_for_list("rows");
            dispatch_msg(
                &[Content::Set(SetOp {
                    slot: "rows".to_string(),
                    data: None,
                })],
                &ctx,
            );
            let reset = before.get_untracked();
            assert!(
                reset.rows.is_empty() && !reset.cast,
                "the handle already mounted hears the reset in place"
            );
            assert!(
                ctx.slot_for_list("rows").get_untracked().rows.is_empty(),
                "a reader after the empty set finds nothing"
            );
        });
    }

    /// `set` writes a list whole — the array shape is the list slot — and `[]` clears it. Clearing is
    /// the same state as never written, so the drawing's default items come back (ADR 0067).
    #[test]
    fn set_writes_a_list_whole() {
        let owner = Owner::new();
        owner.with(|| {
            let ctx = Ctx {
                transport: LeptosTransport {
                    inner: send_wrapper::SendWrapper::new(std::rc::Rc::new(StubTransport)),
                    frame: RwSignal::new(Vec::new()),
                },
                codec: ActiveCodec::Json,
                layout: RwSignal::new(Accrete::text(Default::default())),
                data: RwSignal::new(HashMap::new()),
                list: RwSignal::new(HashMap::new()),
                vals: RwSignal::new(HashMap::new()),
                config: RwSignal::new(None),
                drag: RwSignal::new(None),
                owner: Owner::current().unwrap(),
                loom: None,
                hooks: Hooks::default(),
                tmpl: Default::default(),
                op_tmpl: Default::default(),
                pending: RwSignal::new(HashMap::new()),
            asks: RwSignal::new(HashMap::new()),
            loaded: RwSignal::new(std::collections::HashSet::new()),
            };
            dispatch_msg(
                &[set(
                    "rows",
                    serde_json::json!([
                        {"type": "text", "slot": {"value": {"default": "a"}}},
                        {"type": "text", "slot": {"value": {"default": "b"}}},
                    ]),
                )],
                &ctx,
            );
            assert_eq!(
                ctx.slot_for_list("rows").get_untracked().rows.len(),
                2,
                "an array payload lands in the list table, whole"
            );

            dispatch_msg(&[set("rows", serde_json::json!([]))], &ctx);
            assert!(
                ctx.slot_for_list("rows").get_untracked().rows.is_empty(),
                "`[]` is the clear, and it reads as empty"
            );
        });
    }

    /// Two rows with one id are refused at the boundary — the same rule `append` follows — and the
    /// list keeps what it had.
    #[test]
    fn set_refuses_a_duplicate_id() {
        let owner = Owner::new();
        owner.with(|| {
            let ctx = Ctx {
                transport: LeptosTransport {
                    inner: send_wrapper::SendWrapper::new(std::rc::Rc::new(StubTransport)),
                    frame: RwSignal::new(Vec::new()),
                },
                codec: ActiveCodec::Json,
                layout: RwSignal::new(Accrete::text(Default::default())),
                data: RwSignal::new(HashMap::new()),
                list: RwSignal::new(HashMap::new()),
                vals: RwSignal::new(HashMap::new()),
                config: RwSignal::new(None),
                drag: RwSignal::new(None),
                owner: Owner::current().unwrap(),
                loom: None,
                hooks: Hooks::default(),
                tmpl: Default::default(),
                op_tmpl: Default::default(),
                pending: RwSignal::new(HashMap::new()),
            asks: RwSignal::new(HashMap::new()),
            loaded: RwSignal::new(std::collections::HashSet::new()),
            };
            dispatch_msg(
                &[set(
                    "rows",
                    serde_json::json!([{"type": "text", "id": "one"}]),
                )],
                &ctx,
            );
            dispatch_msg(
                &[set(
                    "rows",
                    serde_json::json!([
                        {"type": "text", "id": "a"},
                        {"type": "text", "id": "a"},
                    ]),
                )],
                &ctx,
            );
            assert_eq!(
                ctx.slot_for_list("rows").get_untracked().rows.len(),
                1,
                "the refused frame must not have landed"
            );
        });
    }

    /// A batch append is one write: the rows land contiguously, in wire order, from one landing spot
    /// — and `-1` still means the head for the batch as a whole (ADR 0067).
    #[test]
    fn append_takes_a_batch() {
        let owner = Owner::new();
        owner.with(|| {
            let ctx = Ctx {
                transport: LeptosTransport {
                    inner: send_wrapper::SendWrapper::new(std::rc::Rc::new(StubTransport)),
                    frame: RwSignal::new(Vec::new()),
                },
                codec: ActiveCodec::Json,
                layout: RwSignal::new(Accrete::text(Default::default())),
                data: RwSignal::new(HashMap::new()),
                list: RwSignal::new(HashMap::new()),
                vals: RwSignal::new(HashMap::new()),
                config: RwSignal::new(None),
                drag: RwSignal::new(None),
                owner: Owner::current().unwrap(),
                loom: None,
                hooks: Hooks::default(),
                tmpl: Default::default(),
                op_tmpl: Default::default(),
                pending: RwSignal::new(HashMap::new()),
            asks: RwSignal::new(HashMap::new()),
            loaded: RwSignal::new(std::collections::HashSet::new()),
            };
            dispatch_msg(
                &[append("chat", 0, vec![json!({"type": "text", "id": "h1"})])],
                &ctx,
            );
            dispatch_msg(
                &[append(
                    "chat",
                    0,
                    vec![
                        json!({"type": "text", "id": "h2"}),
                        json!({"type": "text", "id": "h3"}),
                    ],
                )],
                &ctx,
            );
            assert_eq!(
                ids(&ctx, "chat"),
                ["h1", "h2", "h3"],
                "the batch keeps its wire order after the rows already there"
            );

            dispatch_msg(
                &[append(
                    "chat",
                    -1,
                    vec![
                        json!({"type": "text", "id": "n1"}),
                        json!({"type": "text", "id": "n2"}),
                    ],
                )],
                &ctx,
            );
            assert_eq!(
                ids(&ctx, "chat"),
                ["n1", "n2", "h1", "h2", "h3"],
                "one landing spot for the batch: -1 is the head, and the rest follow in order"
            );
        });
    }

    /// A batch is refused as a unit: two rows with one id — inside the batch or against the list —
    /// leave the list untouched, and an empty batch is a no-op rather than an error.
    #[test]
    fn append_refuses_a_duplicate_in_a_batch() {
        let owner = Owner::new();
        owner.with(|| {
            let ctx = Ctx {
                transport: LeptosTransport {
                    inner: send_wrapper::SendWrapper::new(std::rc::Rc::new(StubTransport)),
                    frame: RwSignal::new(Vec::new()),
                },
                codec: ActiveCodec::Json,
                layout: RwSignal::new(Accrete::text(Default::default())),
                data: RwSignal::new(HashMap::new()),
                list: RwSignal::new(HashMap::new()),
                vals: RwSignal::new(HashMap::new()),
                config: RwSignal::new(None),
                drag: RwSignal::new(None),
                owner: Owner::current().unwrap(),
                loom: None,
                hooks: Hooks::default(),
                tmpl: Default::default(),
                op_tmpl: Default::default(),
                pending: RwSignal::new(HashMap::new()),
            asks: RwSignal::new(HashMap::new()),
            loaded: RwSignal::new(std::collections::HashSet::new()),
            };
            dispatch_msg(
                &[append("chat", 0, vec![json!({"type": "text", "id": "h1"})])],
                &ctx,
            );
            dispatch_msg(
                &[append(
                    "chat",
                    0,
                    vec![
                        json!({"type": "text", "id": "h2"}),
                        json!({"type": "text", "id": "h2"}),
                    ],
                )],
                &ctx,
            );
            assert_eq!(
                ids(&ctx, "chat"),
                ["h1"],
                "two of one id in a batch: refused whole"
            );

            dispatch_msg(
                &[append(
                    "chat",
                    0,
                    vec![
                        json!({"type": "text", "id": "h3"}),
                        json!({"type": "text", "id": "h1"}),
                    ],
                )],
                &ctx,
            );
            assert_eq!(
                ids(&ctx, "chat"),
                ["h1"],
                "one id the list already holds refuses the whole batch, not just that row"
            );

            dispatch_msg(&[append("chat", 0, vec![])], &ctx);
            assert_eq!(
                ids(&ctx, "chat"),
                ["h1"],
                "nothing batched is nothing added"
            );
        });
    }

    /// A remote `patch` of a data slot is the same class of write: it must reach the seam too.
    #[test]
    fn a_remote_patch_reaches_the_slots_seam() {
        let owner = Owner::new();
        owner.with(|| {
            let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
            let sink = seen.clone();
            let observer: SlotObserver = Arc::new(move |name, _val| {
                sink.lock().unwrap().push(name.to_string());
            });
            let ctx = Ctx {
                transport: LeptosTransport {
                    inner: send_wrapper::SendWrapper::new(std::rc::Rc::new(StubTransport)),
                    frame: RwSignal::new(Vec::new()),
                },
                codec: ActiveCodec::Json,
                layout: RwSignal::new(Accrete::text(Default::default())),
                data: RwSignal::new(HashMap::new()),
                list: RwSignal::new(HashMap::new()),
                vals: RwSignal::new(HashMap::new()),
                config: RwSignal::new(None),
                drag: RwSignal::new(None),
                owner: Owner::current().unwrap(),
                loom: None,
                hooks: Hooks {
                    slots: vec![("chat".to_string(), observer)],
                    ..Default::default()
                },
                tmpl: Default::default(),
                op_tmpl: Default::default(),
                pending: RwSignal::new(HashMap::new()),
            asks: RwSignal::new(HashMap::new()),
            loaded: RwSignal::new(std::collections::HashSet::new()),
            };
            // Land a node, then isolate the patch's own notification.
            dispatch_msg(&[set_node("chat", text_node())], &ctx);
            ctx.drain_slots();
            seen.lock().unwrap().clear();

            dispatch_msg(
                &[Content::Patch(PatchOp {
                    slot: "chat".to_string(),
                    id: None,
                    path: "/slot/value/default".to_string(),
                    op: PatchKind::Replace,
                    value: accrete::json::from_value(&serde_json::json!("yo")),
                })],
                &ctx,
            );
            ctx.drain_slots();
            let names = seen.lock().unwrap();
            assert_eq!(
                names.as_slice(),
                ["chat"],
                "a remote patch must reach the host's slots seam"
            );
        });
    }

    /// ADR 0047 §5: a rewriter registered for the exact name runs before the `"*"` one,
    /// whatever order they were registered in. Registration order let a wildcard that was
    /// added first rewrite before the named one.
    #[test]
    fn named_dests_run_before_the_wildcard() {
        let log: Arc<Mutex<Vec<&'static str>>> = Arc::default();
        let mk = |tag: &'static str| {
            let l = Arc::clone(&log);
            Arc::new(move |_: &str, _: Value| {
                l.lock().unwrap().push(tag);
                DestRewrite::Keep
            }) as DestRewriter
        };
        let dests = vec![
            ("*".to_string(), mk("star")),
            ("foo".to_string(), mk("foo")),
        ];
        let _ = apply_dests(&dests, "foo", Value::Null);
        assert_eq!(
            log.lock().unwrap().as_slice(),
            ["foo", "star"],
            "a named rewriter runs before the wildcard"
        );
    }

    /// ADR 0047 §5: a rewriter that refuses the frame (it threw) drops it. An un-rewritten
    /// payload is not a safe fallback when the rewriter does redaction or auth.
    #[test]
    fn a_refusing_dest_rewriter_drops_the_frame() {
        let refuse: DestRewriter = Arc::new(|_: &str, _: Value| DestRewrite::Drop);
        assert!(
            apply_dests(&[("foo".to_string(), refuse)], "foo", Value::Null).is_none(),
            "a Drop rewriter refuses the frame"
        );
    }

    /// M13: a refused write must not leave its edge behind. With the edge left in, a later valid
    /// write is refused as a cycle the data does not contain.
    #[test]
    fn a_rejected_cycle_leaves_no_stale_edge() {
        let reads = |slot: &str| -> Accrete {
            serde_json::from_value(serde_json::json!({"type": "text", "slot": {"value": {"name": slot}}}))
                .unwrap()
        };
        // Real edges: m13_b -> m13_a, m13_c -> m13_a.
        assert!(super::slots::note("m13_b", &reads("m13_a"), true).is_none());
        assert!(super::slots::note("m13_c", &reads("m13_a"), true).is_none());
        // m13_a -> m13_b would close m13_b -> m13_a: refused.
        assert!(super::slots::note("m13_a", &reads("m13_b"), true).is_some());
        // m13_b -> m13_c is valid: it only loops if the refused m13_a -> m13_b edge stayed.
        assert!(
            super::slots::note("m13_b", &reads("m13_c"), true).is_none(),
            "a valid write refused by a stale edge from the rejected cycle"
        );
    }

    /// M13b: a patch changes a slot's references too. A patch that installs a self-referencing
    /// source must be refused at the write, not caught later at render depth 64.
    #[test]
    fn a_patch_that_would_close_a_cycle_is_refused() {
        let owner = Owner::new();
        owner.with(|| {
            let ctx = Ctx {
                transport: LeptosTransport {
                    inner: send_wrapper::SendWrapper::new(std::rc::Rc::new(StubTransport)),
                    frame: RwSignal::new(Vec::new()),
                },
                codec: ActiveCodec::Json,
                layout: RwSignal::new(Accrete::text(Default::default())),
                data: RwSignal::new(HashMap::new()),
                list: RwSignal::new(HashMap::new()),
                vals: RwSignal::new(HashMap::new()),
                config: RwSignal::new(None),
                drag: RwSignal::new(None),
                owner: Owner::current().unwrap(),
                loom: None,
                hooks: Hooks::default(),
                tmpl: Default::default(),
                op_tmpl: Default::default(),
                pending: RwSignal::new(HashMap::new()),
            asks: RwSignal::new(HashMap::new()),
            loaded: RwSignal::new(std::collections::HashSet::new()),
            };
            let node = |slot: &str| -> Accrete {
                serde_json::from_value(
                    serde_json::json!({"type": "text", "slot": {"value": {"name": slot}}}),
                )
                .unwrap()
            };
            dispatch_msg(&[set_node("m13b_p", node("m13b_q"))], &ctx);
            // Patch m13b_p's source slot to itself: p -> p is a cycle; the write must be refused.
            dispatch_msg(
                &[Content::Patch(PatchOp {
                    slot: "m13b_p".into(),
                    id: None,
                    path: "/slot/value/name".into(),
                    op: PatchKind::Replace,
                    value: accrete::json::from_value(&serde_json::json!("m13b_p")),
                })],
                &ctx,
            );
            let kept = ctx.slot_for_data("m13b_p").get_untracked().unwrap();
            assert_eq!(
                kept.value_source().and_then(|b| b.name),
                Some("m13b_q".into()),
                "the refused patch must not have installed the self-reference"
            );
        });
    }

    /// M12: a patch is a first-class write path and can plant a `$stamp`. The patched value must be
    /// expanded before it renders, or the stamp is a silent empty div (ADR 0037).
    #[test]
    fn a_patch_that_plants_a_stamp_expands_it() {
        let owner = Owner::new();
        owner.with(|| {
            let ctx = Ctx {
                transport: LeptosTransport {
                    inner: send_wrapper::SendWrapper::new(std::rc::Rc::new(StubTransport)),
                    frame: RwSignal::new(Vec::new()),
                },
                codec: ActiveCodec::Json,
                layout: RwSignal::new(Accrete::text(Default::default())),
                data: RwSignal::new(HashMap::new()),
                list: RwSignal::new(HashMap::new()),
                vals: RwSignal::new(HashMap::new()),
                config: RwSignal::new(None),
                drag: RwSignal::new(None),
                owner: Owner::current().unwrap(),
                loom: None,
                hooks: Hooks::default(),
                tmpl: std::sync::Arc::new(std::sync::RwLock::new(
                    accrete::template::Templates::new(),
                )),
                op_tmpl: Default::default(),
                pending: RwSignal::new(HashMap::new()),
            asks: RwSignal::new(HashMap::new()),
            loaded: RwSignal::new(std::collections::HashSet::new()),
            };
            ctx.tmpl
                .write()
                .unwrap()
                .register(
                    "m12_stamp",
                    &[],
                    &serde_json::json!({"type": "text", "slot": {"value": {"default": "hi"}}}),
                )
                .unwrap();
            dispatch_msg(
                &[set(
                    "m12",
                    serde_json::json!({"type": "tiles", "children": []}),
                )],
                &ctx,
            );
            // Append a stamp node to the tiles' children; it must be expanded, not left as a stamp.
            dispatch_msg(
                &[Content::Patch(PatchOp {
                    slot: "m12".into(),
                    id: None,
                    path: "/children".into(),
                    op: PatchKind::Append,
                    value: accrete::json::from_value(&serde_json::json!({"type": "stamp", "name": "m12_stamp", "data": {}})),
                })],
                &ctx,
            );
            let kept = ctx.slot_for_data("m12").get_untracked().unwrap();
            let child = kept.borrow_children().and_then(|c| c.first());
            assert!(child.is_some(), "the appended child exists");
            assert!(
                !matches!(child.unwrap(), Accrete::stamp(_)),
                "a patched stamp must be expanded before it renders"
            );
        });
    }

    /// docs/why-not-json-render.md §5: a page may hold several instances (one per region). Stamps are the drawing's
    /// vocabulary, so a name registered by one region's producer must mean nothing to another region —
    /// with the table on `Ctx`, the other instance's node stays a stamp instead of borrowing the first's.
    #[test]
    fn a_stamp_belongs_to_the_instance_that_registered_it() {
        fn ctx() -> Ctx {
            let owner = Owner::new();
            owner.with(|| Ctx {
                transport: LeptosTransport {
                    inner: send_wrapper::SendWrapper::new(std::rc::Rc::new(StubTransport)),
                    frame: RwSignal::new(Vec::new()),
                },
                codec: ActiveCodec::Json,
                layout: RwSignal::new(Accrete::text(Default::default())),
                data: RwSignal::new(HashMap::new()),
                list: RwSignal::new(HashMap::new()),
                vals: RwSignal::new(HashMap::new()),
                config: RwSignal::new(None),
                drag: RwSignal::new(None),
                owner: Owner::current().unwrap(),
                loom: None,
                hooks: Hooks::default(),
                tmpl: Default::default(),
                op_tmpl: Default::default(),
                pending: RwSignal::new(HashMap::new()),
            asks: RwSignal::new(HashMap::new()),
            loaded: RwSignal::new(std::collections::HashSet::new()),
            })
        }

        let first = ctx();
        first
            .tmpl
            .write()
            .unwrap()
            .register(
                "shared_name",
                &[],
                &serde_json::json!({"type": "text", "slot": {"value": {"default": "one"}}}),
            )
            .unwrap();

        let second = ctx();
        second.owner.with(|| {
            dispatch_msg(
                &[set(
                    "iso",
                    serde_json::json!({
                        "type": "tiles",
                        "children": [{"type": "stamp", "name": "shared_name", "data": {}}]
                    }),
                )],
                &second,
            );
        });

        let kept = second.slot_for_data("iso").get_untracked().unwrap();
        let child = kept.borrow_children().and_then(|c| c.first()).unwrap();
        assert!(
            matches!(child, Accrete::stamp(_)),
            "the second instance must not see the first instance's stamp"
        );
        assert!(
            first.tmpl.read().unwrap().get("shared_name").is_some(),
            "the registering instance keeps its own"
        );
    }

    /// Op templates (ADR 0037, amended): a `tmpl` whose body names an action registers in the op
    /// table; a frame-level `stamp` expands to one action per parameter map and splices them in
    /// place — no semantics of the expanded actions are consulted.
    #[test]
    fn an_op_template_expands_a_batch_of_actions_in_place() {
        let owner = Owner::new();
        owner.with(|| {
            let ctx = bare_ctx();
            let tmpl: Content<Accrete> = serde_json::from_value(json!({
                "action": "tmpl",
                "name": "price",
                "params": ["slot", "price"],
                "data": {
                    "action": "set",
                    "slot": "$slot",
                    "data": {"type": "text", "slot": {"value": {"default": "$price"}}}
                }
            }))
            .unwrap();
            let stamp: Content<Accrete> = serde_json::from_value(json!({
                "action": "stamp",
                "name": "price",
                "data": [
                    {"slot": "p0", "price": "￥1.00"},
                    {"slot": "p1", "price": "￥2.00"}
                ]
            }))
            .unwrap();
            dispatch_msg(&[tmpl, stamp], &ctx);
            for (slot, want) in [("p0", "￥1.00"), ("p1", "￥2.00")] {
                let node = ctx.slot_for_data(slot).get_untracked().unwrap();
                assert_eq!(
                    node.value_source()
                        .and_then(|s| s.default)
                        .map(|v| accrete::json::to_value(&v)),
                    Some(json!(want)),
                    "the batch's {slot} landed"
                );
            }
            assert!(ctx.op_tmpl.read().unwrap().params("price").is_some());
        });
    }

    /// Op template registration is unchecked (ADR 0083): a body that is not an action and
    /// `params` that do not match are stored as given; a malformed definition fails only when a
    /// stamp instance expands. A hole can stand as a whole JSON value, not only as a string.
    #[test]
    fn an_op_template_is_stored_unchecked_and_fails_only_at_expansion() {
        let owner = Owner::new();
        owner.with(|| {
            let ctx = bare_ctx();
            let bad: Content<Accrete> = serde_json::from_value(json!({
                "action": "tmpl",
                "name": "bad",
                "params": [],
                "data": {"action": "nope"}
            }))
            .unwrap();
            let loose: Content<Accrete> = serde_json::from_value(json!({
                "action": "tmpl",
                "name": "loose",
                "params": ["node", "unused"],
                "data": {"action": "set", "slot": "s", "data": "$node"}
            }))
            .unwrap();
            dispatch_msg(&[bad, loose], &ctx);
            assert_eq!(ctx.op_tmpl.read().unwrap().len(), 2);
            assert!(ctx.op_tmpl.read().unwrap().params("loose").is_some());

            let good: Content<Accrete> = serde_json::from_value(json!({
                "action": "stamp",
                "name": "loose",
                "data": {"node": {"type": "text", "slot": {"value": {"default": "ok"}}}}
            }))
            .unwrap();
            let bad_stamp: Content<Accrete> = serde_json::from_value(json!({
                "action": "stamp",
                "name": "bad",
                "data": {}
            }))
            .unwrap();
            dispatch_msg(&[bad_stamp, good], &ctx);
            assert_eq!(
                ctx.slot_for_data("s")
                    .get_untracked()
                    .and_then(|node| {
                        node.value_source()
                            .and_then(|s| s.default)
                            .map(|v| accrete::json::to_value(&v))
                    }),
                Some(json!("ok")),
                "a whole-object hole expands and the malformed instance is dropped without taking the frame with it"
            );
        });
    }

    /// A panel bound to `shown` holds this slot handle. Clearing it used to drop the table entry,
    /// so the mounted handle never heard the clear (the modal stayed open) and the next write made
    /// a new handle it never saw (the modal could not reopen).
    #[test]
    fn an_empty_set_reaches_the_data_handle_already_mounted() {
        let owner = Owner::new();
        owner.with(|| {
            let ctx = bare_ctx();
            let held = ctx.slot_for_data("panel");
            dispatch_msg(&[set_node("panel", text_node())], &ctx);
            assert!(held.get_untracked().is_some());
            dispatch_msg(
                &[Content::Set(SetOp {
                    slot: "panel".to_string(),
                    data: None,
                })],
                &ctx,
            );
            assert!(
                held.get_untracked().is_none(),
                "the mounted handle hears the clear"
            );
            dispatch_msg(&[set_node("panel", text_node())], &ctx);
            assert!(
                held.get_untracked().is_some(),
                "the next write reaches the same handle"
            );
        });
    }
    #[test]
    fn fill_replaces_only_the_parent_subtree_and_honors_token() {
        let owner = Owner::new();
        owner.with(|| {
            let ctx = bare_ctx();
            dispatch_msg(
                &[
                    append(
                        "rows",
                        0,
                        vec![
                            serde_json::json!({"type": "text", "id": "a"}),
                            serde_json::json!({"type": "text", "id": "a/x"}),
                            serde_json::json!({"type": "text", "id": "a/y"}),
                            serde_json::json!({"type": "text", "id": "b"}),
                        ],
                    ),
                    Content::Fill(content::FillOp {
                        slot: "rows".into(),
                        path: vec!["a".into()],
                        data: vec![serde_json::from_value(serde_json::json!({"type": "text", "id": "a/z"})).unwrap()],
                        token: None,
                    }),
                ],
                &ctx,
            );
            assert_eq!(ids(&ctx, "rows"), vec!["a", "a/z", "b"]);

            let key = ("rows".to_string(), vec!["a".to_string()]);
            ctx.asks.update(|m| {
                m.insert(key.clone(), "t1".into());
            });
            let stale: Content<Accrete> = Content::Fill(content::FillOp {
                slot: "rows".into(),
                path: vec!["a".into()],
                data: vec![serde_json::from_value(serde_json::json!({"type": "text", "id": "a/stale"})).unwrap()],
                token: Some("old".into()),
            });
            // Token must match the latest ask; a stale fill is ignored.
            dispatch_msg(&[stale], &ctx);
            assert_eq!(ids(&ctx, "rows"), vec!["a", "a/z", "b"]);

            let fresh: Content<Accrete> = Content::Fill(content::FillOp {
                slot: "rows".into(),
                path: vec!["a".into()],
                data: vec![serde_json::from_value(serde_json::json!({"type": "text", "id": "a/ok"})).unwrap()],
                token: Some("t1".into()),
            });
            dispatch_msg(&[fresh], &ctx);
            assert_eq!(ids(&ctx, "rows"), vec!["a", "a/ok", "b"]);
            assert!(ctx.asks.get_untracked().get(&key).is_none());
            assert!(ctx.loaded.get_untracked().contains(&key));
        });
    }

}

#[cfg(test)]
mod uplink_bytes_tests {
    use super::{Ctx, Hooks, LeptosTransport};
    use accrete::Accrete;
    use content::Outflow;
    use content::codec::ActiveCodec;
    use leptos::prelude::*;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use transport::Transport;

    /// A transport that keeps what it is handed. The trait takes bytes now: the boot encodes.
    #[derive(Clone, Default)]
    struct Capture(Arc<Mutex<Vec<Vec<u8>>>>);

    impl Transport for Capture {
        fn emit(&self, bytes: Vec<u8>) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()>>> {
            self.0.lock().unwrap().push(bytes);
            Box::pin(async {})
        }
        fn on(&self) -> futures::stream::LocalBoxStream<'static, Vec<u8>> {
            Box::pin(futures::stream::empty())
        }
    }

    #[test]
    fn the_boot_encodes_the_outflow_once_with_the_page_codec() {
        let owner = Owner::new();
        owner.with(|| {
            let capture = Capture::default();
            let seen = capture.0.clone();
            let ctx = Ctx {
                transport: LeptosTransport {
                    inner: send_wrapper::SendWrapper::new(std::rc::Rc::new(capture)),
                    frame: RwSignal::new(Vec::new()),
                },
                codec: ActiveCodec::Json,
                layout: RwSignal::new(Accrete::text(Default::default())),
                data: RwSignal::new(HashMap::new()),
                list: RwSignal::new(HashMap::new()),
                vals: RwSignal::new(HashMap::new()),
                config: RwSignal::new(None),
                drag: RwSignal::new(None),
                owner: Owner::current().unwrap(),
                loom: None,
                hooks: Hooks::default(),
                tmpl: Default::default(),
                op_tmpl: Default::default(),
                pending: RwSignal::new(HashMap::new()),
            asks: RwSignal::new(HashMap::new()),
            loaded: RwSignal::new(std::collections::HashSet::new()),
            };
            futures::executor::block_on(ctx.send(
                "chan",
                Some("row".to_owned()),
                serde_json::json!({ "t": 1 }),
            ));
            let frames = seen.lock().unwrap();
            assert_eq!(frames.len(), 1, "one emit, encoded once");
            let out: Outflow = ActiveCodec::Json.decode(&frames[0]).expect("decode");
            assert_eq!(out.dest, "chan", "the uplink word is dest, not name");
            assert_eq!(out.id.as_deref(), Some("row"));
            assert_eq!(accrete::json::to_value(&out.data), serde_json::json!({ "t": 1 }));
        });
    }


}

/// Check a preloaded template definition before a mount starts. Node templates validate at
/// registration (the same check as `Templates::register`); op templates are stored as given.
pub fn validate_template(def: &content::InfluxTmpl) -> Result<(), String> {
    if def.data.get("action").is_some() {
        return Ok(());
    }
    let params: Vec<&str> = def.params.iter().map(String::as_str).collect();
    let body = accrete::json::to_value(&def.data);
    accrete::template::Templates::new().register(&def.name, &params, &body)
}

