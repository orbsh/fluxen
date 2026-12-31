use crate::Ctx;
use accrete::{Accrete, AccreteOps, DestBind, SlotBind};
use leptos::prelude::*;
use serde_json::Value;
use std::sync::{Arc, Mutex};

// Append common CSS: a non-horizontal Box/Case/Text/Tab/Picker gets `col`, and the class list is extended.
//
// `Tiles` is left out: it names its own direction from `attrs.dir` (ADR 0035), and a second opinion
// here would fight it — `dir: row` has to be able to say row, whatever this function would add.

/// The primary read channel (ADR 0031 §2: `source` is where a value comes from).
pub fn source(accrete: &impl AccreteOps) -> Option<SlotBind> {
    accrete.value_source()
}

/// `source.default` — the literal, or the value to use while the slot is empty.
pub fn use_default(accrete: &impl AccreteOps) -> Option<Value> {
    accrete
        .value_source()
        .and_then(|b| b.default)
        .map(|v| accrete::json::to_value(&v))
}

/// The slot name of the primary read channel; None = a literal.
pub fn use_source_id(accrete: &impl AccreteOps) -> Option<String> {
    source(accrete).and_then(|b| b.name)
}

/// A source slot rendered as rows (`ctx.list`). No slot = no rows, not "one row":
/// a list channel without an address has nothing to page through.
pub fn use_source_list(
    ctx: &Ctx,
    accrete: &impl AccreteOps,
) -> Option<std::sync::Arc<Vec<std::sync::Arc<Accrete>>>> {
    bind_list(ctx, source(accrete).as_ref())
}

/// Same, for a named second channel (`select.options`, `pages.select`).
pub fn bind_list(
    ctx: &Ctx,
    bind: Option<&SlotBind>,
) -> Option<std::sync::Arc<Vec<std::sync::Arc<Accrete>>>> {
    bind.and_then(|b| b.name.as_ref())
        .map(|slot| ctx.slot_for_list(slot).get().rows)
}

/// One field out of a slot's value (ADR 0106): the data path expression or template the bind
/// names, evaluated on the value; the value itself when there is no path.
pub(crate) fn extract(v: Value, path: Option<&accrete::Value>) -> Option<Value> {
    let Some(p) = path else { return Some(v) };
    let spec = accrete::json::to_value(p);
    match accrete::path::eval(&v, &spec) {
        Ok(out) => Some(out),
        Err(e) => {
            tracing::warn!("source path {spec}: {e}");
            None
        }
    }
}

/// Resolve one channel to a value (ADR 0031 §1: one resolution path).
///
/// No slot: the channel is a literal. With a slot: `local` reads the page's
/// `vals` table, `remote` reads the slot's node, `both` prefers the local
/// assignment (a draft) and falls back to the far side. An empty slot falls
/// back to `default` — the value to show before anything was sent.
///
/// `tracked == false` is for the initial display of a component that also
/// emits: subscribing to a slot it writes would rebuild it from its own send.
pub fn value_of(ctx: &Ctx, bind: Option<&SlotBind>, tracked: bool) -> Option<Value> {
    let b = bind?;
    let Some(slot) = &b.name else {
        return b.default.as_ref().map(accrete::json::to_value);
    };
    let read_data = |src: &str| -> Option<std::sync::Arc<Accrete>> {
        if tracked {
            ctx.slot_for_data(src).get()
        } else {
            ctx.slot_for_data(src).get_untracked()
        }
    };
    let read_val = |s: &str| -> Option<Value> {
        if tracked {
            ctx.slot_for_value(s).get()
        } else {
            ctx.slot_for_value(s).get_untracked()
        }
    };
    // The `vals` table decides first — MEMBER by member: a page that chose one member has not chosen the
    // others, so a path that misses here is not "no value", it is "the far side still decides this one"
    // (ADR 0038 §2 revised: options are ordinary values, and their precedence is the ordinary one).
    if b.local()
        && let Some(v) = read_val(slot)
        && let Some(v) = extract(v, b.path.as_ref())
    {
        return Some(v);
    }
    if b.remote()
        && let Some(node) = read_data(slot)
    {
        return match b.path.as_ref() {
            Some(p) => {
                let spec = accrete::json::to_value(p);
                match node.get_at_value(p) {
                    Ok(v) => Some(v),
                    // The node's wire shape is one place a path can land; its PAYLOAD (`source.default`) is the
                    // other, and it is where a slot's value actually lives (ADR 0012).
                    Err(e) => node
                        .value_source()
                        .and_then(|s| s.default)
                        .map(|v| accrete::json::to_value(&v))
                        .and_then(|d| accrete::path::eval(&d, &spec).ok())
                        .or_else(|| {
                            // Both the wire shape and the payload missed: the expression is wrong for this
                            // node. Say so with the original miss.
                            tracing::warn!("source {slot:?} path {spec}: {e}");
                            None
                        }),
                }
            }
            // Same-slot pass-through: the payload node's value first, then its source default,
            // else our default (payload slots carry `Payload { value }`, not a SlotBind default).
            None => node
                .payload_value()
                .map(accrete::json::to_value)
                .or_else(|| {
                    node.value_source()
                        .and_then(|s| s.default)
                        .map(|v| accrete::json::to_value(&v))
                })
                .or_else(|| b.default.as_ref().map(accrete::json::to_value)),
        };
    }
    b.default.as_ref().map(accrete::json::to_value)
}

pub fn use_source(ctx: &Ctx, accrete: &impl AccreteOps) -> Option<Value> {
    value_of(ctx, source(accrete).as_ref(), true)
}

/// Non-reactive variant: the initial value of a component that emits.
pub fn use_source_untracked(ctx: &Ctx, accrete: &impl AccreteOps) -> Option<Value> {
    value_of(ctx, source(accrete).as_ref(), false)
}

/// The write channel (ADR 0031 §2: `sink` is where a value goes). None = the
/// node does not write anywhere, so the caller keeps its local-only behaviour.
pub fn use_target(ctx: Ctx, accrete: &impl AccreteOps) -> Option<impl Fn(Value)> {
    let sink = accrete.value_sink()?;
    let id = node_id(accrete);
    Some(move |val| {
        let ctx = ctx.clone();
        ctx.emit(&sink, id.clone(), val);
    })
}

/// The emitting node's own id (ADR 0010: the wrapper object's `id` = the emitting node's id).
/// An empty string counts as no identity — the same convention as row identity (`''` does not make an id).
pub(crate) fn node_id(accrete: &impl AccreteOps) -> Option<String> {
    accrete.get_id().clone().filter(|s| !s.is_empty())
}

/// One packed field: the `tag` the loom keys it by, the signal holding it, and the value it
/// started with (`reset: default` restores exactly this). Cloning shares every signal, which is
/// how a pulled child loom holds the same field its parent's scope owns (ADR 0072).
#[derive(Clone)]
pub struct Field {
    pub name: String,
    pub sig: RwSignal<Value>,
    pub initial: Value,
    /// What `reset: clear` writes: the field's own empty, not re-derived from the current shape.
    pub empty: Value,
    /// Bumped whenever a scheduled notification must be forgotten: a newer keystroke, a send, a reset.
    /// The timer that fires with an old generation does nothing.
    pub pending: RwSignal<u64>,
    /// The open debounce/throttle timeout. The timer callback runs outside the reactive owner, so it
    /// must be cleared when the loom unmounts: otherwise the page is gone and its field signals are
    /// disposed by the time a 250 ms window closes.
    pub timer: Arc<Mutex<Option<leptos::leptos_dom::helpers::TimeoutHandle>>>,
    /// When this field's change last reached the loom, in `Date.now()` milliseconds — the throttle's
    /// clock.
    pub last_fire: RwSignal<f64>,
}

impl Field {
    pub fn new(name: String, sig: RwSignal<Value>, initial: Value) -> Self {
        let empty = empty_like(&initial);
        Self::with_empty(name, sig, initial, empty)
    }

    /// A field whose empty value is its own rule rather than its JSON shape — an upload record's
    /// empty is `null` / `[]`, not `{}` (ADR 0074).
    pub fn with_empty(name: String, sig: RwSignal<Value>, initial: Value, empty: Value) -> Self {
        Self {
            name,
            sig,
            initial,
            empty,
            pending: RwSignal::new(0),
            timer: Arc::new(Mutex::new(None)),
            last_fire: RwSignal::new(0.0),
        }
    }

    /// Forget whatever was scheduled for this field (a send or a reset happened; the value it would
    /// have carried is no longer the one on screen).
    fn cancel(&self) {
        self.pending.set(self.pending.get_untracked() + 1);
        self.cancel_timer();
    }

    /// Clear the open timeout without touching the generation counter: used when replacing a window
    /// and when the owning loom unmounts.
    pub(crate) fn cancel_timer(&self) {
        if let Ok(mut open) = self.timer.lock()
            && let Some(handle) = open.take() {
                handle.clear();
            }
    }
}

/// What a loom hands down to its fields (ADR 0032): the keys it packs, when
/// it sends (`modes`), and where the packed object goes (`sink`). Built by
/// `loom_` and injected into `Ctx.loom`; fields and nested looms read it
/// from the ctx clone they were rendered with, so ownership follows the clone
/// chain, not render order.
pub struct LoomState {
    /// Keys in walk order, so a pack is deterministic.
    pub fields: Vec<Field>,
    pub modes: accrete::SubmitSet,
    /// The chord for this loom's `enter` trigger: `None` = plain Enter, `Some` = that modifier + Enter.
    pub enter_modifier: Option<accrete::EnterModifier>,
    /// What the fields become after a send (ADR 0032 §4).
    pub reset: accrete::ResetMode,
    /// How many sends were granted: `None` or `-1` = unlimited, `n` = n more allowed.
    pub sends: Option<i64>,
    /// Sends left. Starts at `sends`; each send takes one; zero locks the loom.
    pub remaining: RwSignal<i64>,
    /// Nested looms, so a reset travels down the same tree a pack travels up.
    pub children: StoredValue<Vec<std::sync::Arc<LoomState>>>,
    pub sink: Option<DestBind>,
    /// This submission's instance id — not a field name.
    pub id: Option<String>,
    /// Enclosing loom, for `enter`/`button` bubbling.
    pub parent: Option<std::sync::Arc<LoomState>>,
    /// The parent's signal this loom's own packed object lands in (keyed by
    /// its `tag`, or its `id`). None for a top-level loom.
    pub mirror: Option<RwSignal<Value>>,
    /// This loom's own key in its parent's packed object (its `tag`), when it has one. A `source`
    /// object is cut by these keys on the way down (ADR 0064).
    pub key: Option<String>,
    /// The object slot this loom declared itself. `None` means it takes the nearest one above it,
    /// or nothing at all.
    pub source: Option<crate::ctx::ValueSlot>,
    /// The `SlotBind.path` expression of the slot above (ADR 0106): evaluated on the slot's value
    /// before tag distribution. `None` = the value is used as it stands.
    pub source_path: Option<accrete::Value>,
    /// `attrs.flatten` (ADR 0072): this loom's own scope pulls the keys of its direct child looms.
    pub flatten: bool,
    /// This loom sits in a flattening parent's scope: its fields are shared with the parent's
    /// fields, and its own `tag` is not a key anywhere.
    pub pulled: bool,
    /// In-flight uploads under this loom (ADR 0074): a loom with a busy upload refuses to submit,
    /// so a click cannot send the value the upload is about to replace.
    pub busy: RwSignal<u32>,
}

impl LoomState {
    pub fn field_entry(&self, tag: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.name == tag)
    }

    pub fn field(&self, tag: &str) -> Option<RwSignal<Value>> {
        self.field_entry(tag).map(|f| f.sig)
    }

    /// The packed object: `{tag: value, …}` in walk order (untracked — a send
    /// reads a snapshot and must not make the reader a subscriber).
    pub fn pack(&self) -> Value {
        let mut m = serde_json::Map::new();
        for f in &self.fields {
            m.insert(f.name.clone(), f.sig.get_untracked());
        }
        Value::Object(m)
    }

    /// Sends left; `-1` (or no `sends`) is unlimited.
    pub fn unlimited(&self) -> bool {
        self.sends.is_none_or(|n| n < 0)
    }

    /// One send happened: take one off, if there is anything to take.
    /// Drop every scheduled notification in this loom and everything nested under it. Called by a send:
    /// a frame that has just packed the fields must not be followed by a stale keystroke arriving late.
    fn cancel_pending(&self) {
        for f in &self.fields {
            f.cancel();
        }
        self.children.with_value(|kids| {
            for k in kids {
                k.cancel_pending();
            }
        });
    }

    fn count_send(&self) {
        if self.unlimited() {
            return;
        }
        let left = self.remaining.get_untracked();
        if left > 0 {
            self.remaining.set(left - 1);
        }
    }

    /// After a send: this loom's `reset` governs **every field it packed**, nested looms included — a
    /// submission is one object, so the aftermath is one decision. A nested loom that sends on its own
    /// applies its own mode, over its own subtree only (it never reaches up).
    fn reset_fields(&self) {
        // A reset changes what the next keystroke will carry, so anything the last one scheduled is
        // about to be wrong: drop it rather than let it resurrect the cleared value.
        self.cancel_pending();
        if !matches!(self.reset, accrete::ResetMode::Keep) {
            self.reset_subtree(self.reset);
            refresh_inner(self);
        }
    }

    /// Post-order, so a child's cleared pack lands in the parent's slot for it before the parent refreshes.
    fn reset_subtree(&self, mode: accrete::ResetMode) {
        for f in &self.fields {
            let next = match mode {
                accrete::ResetMode::Clear => f.empty.clone(),
                accrete::ResetMode::Default => f.initial.clone(),
                accrete::ResetMode::Keep => f.sig.get_untracked(),
            };
            f.sig.set(next);
        }
        self.children.with_value(|kids| {
            for k in kids {
                k.reset_subtree(mode);
            }
        });
        refresh_inner(self);
    }
}

/// The empty value of the same shape: what `reset: clear` writes. A string becomes `""`, a number `0`,
/// a bool `false`, an object `{}` — the shape stays what the field is, only its content goes.
pub fn empty_like(like: &Value) -> Value {
    match like {
        Value::String(_) => Value::String(String::new()),
        Value::Number(_) => Value::from(0.0),
        Value::Bool(_) => Value::Bool(false),
        Value::Array(_) => Value::Array(Vec::new()),
        Value::Object(_) => Value::Object(serde_json::Map::new()),
        Value::Null => Value::Null,
    }
}

/// The loom that owns the send count for this ctx: the nearest one that declares `sends` **or** its
/// own `sink`. A loom that sends itself (it has a sink) is its own owner — an ancestor's spent grant
/// does not silence it, and its own `sends` (or none = unlimited) is the only count that applies
/// (ADR 0032 §7). A nested loom with no sink packs into its parent and never sends, so it inherits.
pub fn lock_owner(b: Option<&std::sync::Arc<LoomState>>) -> Option<std::sync::Arc<LoomState>> {
    let mut cur = b.cloned();
    while let Some(b) = cur {
        if b.sends.is_some() || b.sink.is_some() {
            return Some(b);
        }
        cur = b.parent.clone();
    }
    None
}

/// Used up? A loom that declared `sends` and has none left is locked: its fields are disabled and
/// `submit` refuses (the count is the page's own guard, not a permission — the far side still decides).
pub fn locked(b: Option<&std::sync::Arc<LoomState>>) -> bool {
    lock_owner(b).is_some_and(|b| !b.unlimited() && b.remaining.get() <= 0)
}

/// An upload is in flight in this loom's scope: its send controls stay disabled and `submit` refuses.
pub fn busy(b: Option<&std::sync::Arc<LoomState>>) -> bool {
    b.is_some_and(|b| b.busy.get() > 0)
}

/// Mark every loom above an in-flight upload as busy (the upload's own loom and its ancestors,
/// because an enclosing loom's pack includes the nested one).
pub fn mark_busy(b: Option<&std::sync::Arc<LoomState>>) {
    let mut cur = b.cloned();
    while let Some(l) = cur {
        l.busy.set(l.busy.get_untracked() + 1);
        cur = l.parent.clone();
    }
}

/// Release one busy mark taken by [`mark_busy`].
pub fn unmark_busy(b: Option<&std::sync::Arc<LoomState>>) {
    let mut cur = b.cloned();
    while let Some(l) = cur {
        let n = l.busy.get_untracked();
        l.busy.set(n.saturating_sub(1));
        cur = l.parent.clone();
    }
}

/// The key a loom contributes to its parent's object: its `tag`, and only its `tag`. Tag is the name a node
/// takes in the loom that packs it — the same rule a field follows (ADR 0032 §4). `id` is not a name: it is
/// this submission's identity, and letting it double as a key would make the parent's shape move when someone
/// gave a nested loom an id for matching replies. `dest` is not a name either: it is where the inner loom's
/// own sends go, which is a different fact (the autocomplete in §4 sends to `mentions` while the outer object
/// calls it `mention`). No tag = an unnamed group, which packs nothing into the parent. Empty strings are
/// absent, same rule as `node_id`.
pub fn loom_key(tag: &Option<String>) -> Option<String> {
    tag.clone().filter(|s| !s.is_empty())
}

/// Write this loom's packed object into its parent's slot, then do the same
/// up the chain: an outer pack reads the inner one, so the inner lands first.
pub fn refresh(b: &std::sync::Arc<LoomState>) {
    refresh_inner(b);
}

fn refresh_inner(b: &LoomState) {
    if let Some(m) = &b.mirror {
        m.set(b.pack());
    }
    if let Some(p) = &b.parent {
        refresh_inner(p);
    }
}

/// Send the loom's packed object to its own sink — the only exit for the
/// fields it claimed (ADR 0032). Refresh first so enclosing objects are current
/// even when the outer loom never sends.
pub fn submit(ctx: &Ctx, b: &std::sync::Arc<LoomState>) {
    if locked(Some(b)) || b.busy.get_untracked() > 0 {
        return;
    }
    // This send *is* the flush: the fields already hold what is on screen (a keystroke writes them
    // synchronously), so all a pending window can do now is send the same value again later.
    b.cancel_pending();
    refresh(b);
    if let Some(sink) = &b.sink {
        ctx.emit(sink, b.id.clone(), b.pack());
        // One send happened, so one comes off. Reset after the count, so a loom granted `sends: 1`
        // sends once and is locked while its fields are already back to their starting value.
        b.count_send();
    }
    b.reset_fields();
}

/// The nearest enclosing loom that declares `mode`. Nearest wins so one
/// interaction is one send: a nested loom cannot make its parent send again.
pub fn nearest(
    b: Option<&std::sync::Arc<LoomState>>,
    mode: accrete::SubmitMode,
) -> Option<std::sync::Arc<LoomState>> {
    let mut cur = b.cloned();
    while let Some(b) = cur {
        if b.modes.has(mode) {
            return Some(b);
        }
        cur = b.parent.clone();
    }
    None
}

/// A field's value changed. The value itself is already written (a keystroke writes the field's signal
/// synchronously, so the display never waits); what the field's `emit` decides is when the *loom* hears
/// about it, which is all `submit: [change]` turns into frames (ADR 0032 §8).
///
/// `None` for `emit` is the wire's absence, and absence means a 250 ms debounce — the same default the
/// schema shows. `{debounce: 0}` is the way back to a frame per keystroke.
pub fn field_changed(
    ctx: &Ctx,
    b: Option<&std::sync::Arc<LoomState>>,
    name: &str,
    emit: Option<accrete::Emit>,
) {
    let Some(b) = b else { return };
    // Enclosing objects see the new value at once either way: the timing is about frames, not about
    // whether a nested loom's mirror is current.
    refresh(b);
    let window = emit.unwrap_or_default();
    if window.is_throttle() {
        throttled(ctx, b, name, window.millis());
    } else if window.millis() == 0 {
        settle_change(ctx, b);
    } else {
        after_quiet(ctx, b, name, window.millis(), false);
    }
}

/// The change reaches the loom: send from whichever loom declares `change` (nearest wins, so a nested
/// loom cannot make its parent send again).
fn settle_change(ctx: &Ctx, b: &std::sync::Arc<LoomState>) {
    if let Some(owner) = nearest(Some(b), accrete::SubmitMode::Change) {
        submit(ctx, &owner);
    }
}

/// `{throttle: ms}`: the first change goes at once, later ones coalesce into at most one per window,
/// and the window's last value lands when the window closes.
fn throttled(ctx: &Ctx, b: &std::sync::Arc<LoomState>, name: &str, ms: u32) {
    let Some(f) = b.fields.iter().find(|f| f.name == name) else {
        return;
    };
    let now = js_sys::Date::now();
    let window = f64::from(ms);
    if window <= 0.0 || now - f.last_fire.get_untracked() >= window {
        f.last_fire.set(now);
        settle_change(ctx, b);
    } else {
        let wait = (window - (now - f.last_fire.get_untracked()))
            .ceil()
            .max(1.0) as u32;
        after_quiet(ctx, b, name, wait, true);
    }
}

/// Schedule the change for `ms` from now, replacing whatever this field had pending. `fire` on the way
/// out is what turns a throttle's trailing edge into the next window's opening time.
fn after_quiet(ctx: &Ctx, b: &std::sync::Arc<LoomState>, name: &str, ms: u32, fire: bool) {
    let Some(f) = b.fields.iter().find(|f| f.name == name) else {
        return;
    };
    let generation = f.pending.get_untracked() + 1;
    f.pending.set(generation);
    f.cancel_timer();
    let timer = Arc::clone(&f.timer);
    let (b2, name2, ctx2) = (std::sync::Arc::clone(b), name.to_string(), ctx.clone());
    match leptos::leptos_dom::helpers::set_timeout_with_handle(
        move || {
            if let Ok(mut open) = timer.lock() {
                open.take();
            }
            let Some(f) = b2.fields.iter().find(|f| f.name == name2) else {
                return;
            };
            // A newer keystroke, a send or a reset has spoken since: this timer is history.
            if f.pending.get_untracked() != generation {
                return;
            }
            if fire {
                f.last_fire.set(js_sys::Date::now());
            }
            settle_change(&ctx2, &b2);
        },
        std::time::Duration::from_millis(u64::from(ms)),
    ) {
        Ok(handle) => {
            if let Ok(mut open) = f.timer.lock() {
                *open = Some(handle);
            }
        }
        Err(e) => tracing::warn!("loom: could not start the field timer: {e:?}"),
    }
}

/// Enter was pressed in a field with `modifier`: the nearest enclosing loom that declares `enter`
/// for that chord sends. `None` is plain Enter; a loom whose `enter_modifier` is `Some` is skipped
/// for that chord. Returns whether a loom consumed the key (the input then prevents its default).
pub fn enter_pressed(
    ctx: &Ctx,
    b: Option<&std::sync::Arc<LoomState>>,
    modifier: Option<accrete::EnterModifier>,
) -> bool {
    let mut cur = b.cloned();
    while let Some(state) = cur {
        if state.modes.has(accrete::SubmitMode::Enter) && state.enter_modifier == modifier {
            submit(ctx, &state);
            return true;
        }
        cur = state.parent.clone();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::node_id;
    use accrete::Accrete;
    use serde_json::{Value, json};

    fn accrete(v: Value) -> Accrete {
        serde_json::from_value(v).expect("valid accrete")
    }

    #[test]
    fn clear_keeps_the_shape_and_drops_the_content() {
        use super::empty_like;
        use serde_json::json;
        assert_eq!(empty_like(&json!("typed")), json!(""));
        assert_eq!(empty_like(&json!(42)), json!(0.0));
        assert_eq!(empty_like(&json!(true)), json!(false));
        assert_eq!(empty_like(&json!({"a": 1})), json!({}));
        assert_eq!(empty_like(&json!([1, 2])), json!([]));
    }

    #[test]
    fn node_id_is_the_emitting_nodes_own_id() {
        let n = accrete(json!({"type": "input", "id": "in1"}));
        assert_eq!(node_id(&n).as_deref(), Some("in1"));
    }

    #[test]
    fn node_id_is_absent_without_an_id() {
        let n = accrete(json!({"type": "input"}));
        assert_eq!(node_id(&n), None);
    }

    #[test]
    fn node_id_treats_an_empty_id_as_absent() {
        let n = accrete(json!({"type": "input", "id": ""}));
        assert_eq!(node_id(&n), None);
    }

    #[test]
    fn a_nested_loom_is_named_by_its_tag_and_nothing_else() {
        use super::loom_key;

        assert_eq!(loom_key(&Some("mention".into())), Some("mention".into()));
        assert_eq!(loom_key(&Some(String::new())), None);
        assert_eq!(loom_key(&None), None);
        // An id is identity, not a name: it must not decide the parent object's shape.
        let n = accrete(json!({"type": "loom", "id": "login-42"}));
        let Accrete::loom(b) = &n else {
            panic!("expected loom")
        };
        assert_eq!(loom_key(&b.tag), None);
    }

    /// M14: a loom that sends its own (it declares a sink) is its own lock owner. An ancestor's spent
    /// grant must not silence it, and its own `sends` is the only count that applies (ADR 0032 §7).
    #[test]
    fn an_inner_loom_with_its_own_sink_is_its_own_lock_owner() {
        use super::{LoomState, locked};
        use leptos::prelude::{Owner, RwSignal, Set, StoredValue};
        use std::sync::Arc;

        let owner = Owner::new();
        owner.with(|| {
            let loom = |sends: Option<i64>, dest: Option<&str>, parent: Option<Arc<LoomState>>| {
                Arc::new(LoomState {
                    fields: Vec::new(),
                    modes: Default::default(),
                    enter_modifier: None,
                    reset: Default::default(),
                    sends,
                    remaining: RwSignal::new(sends.unwrap_or(-1)),
                    children: StoredValue::new(Vec::new()),
                    sink: dest.map(|d| accrete::DestBind {
                        name: Some(d.into()),
                        ..Default::default()
                    }),
                    id: None,
                    parent,
                    mirror: None,
                    key: None,
                    source: None,
                    source_path: None,
                    flatten: false,
                    pulled: false,
                    busy: RwSignal::new(0),
                })
            };
            let outer = loom(Some(1), Some("out"), None);
            outer.remaining.set(0); // the outer grant is spent
            let inner = loom(None, Some("in"), Some(Arc::clone(&outer)));
            assert!(
                !locked(Some(&inner)),
                "an inner loom with its own sink is governed by its own grant, not the outer's spent one"
            );
            assert!(locked(Some(&outer)), "the outer is still spent");
        });
    }
}

#[cfg(test)]
mod extract_tests {
    use super::extract;
    use serde_json::json;

    fn path(v: serde_json::Value) -> accrete::Value {
        accrete::json::from_value(&v)
    }

    #[test]
    fn extract_follows_a_data_path() {
        let v = json!({"spec": {"a": 1}});
        assert_eq!(
            extract(v, Some(&path(json!("$.spec")))),
            Some(json!({"a": 1}))
        );
    }

    #[test]
    fn extract_follows_an_array_index() {
        let v = json!([10, 20, 30]);
        assert_eq!(extract(v, Some(&path(json!("$.1")))), Some(json!(20)));
    }

    #[test]
    fn extract_evaluates_a_template() {
        let v = json!({"a": 1, "b": "x"});
        assert_eq!(
            extract(v, Some(&path(json!({"swap": "$.b", "keep": "$.a"})))),
            Some(json!({"swap": "x", "keep": 1}))
        );
    }

    #[test]
    fn extract_with_no_path_is_the_value() {
        let v = json!({"a": 1});
        assert_eq!(extract(v, None), Some(json!({"a": 1})));
    }

    #[test]
    fn extract_miss_is_none() {
        let v = json!({"a": 1});
        assert_eq!(extract(v.clone(), Some(&path(json!("$.nope")))), None);
        assert_eq!(extract(v.clone(), Some(&path(json!("/a")))), None);
    }
}
