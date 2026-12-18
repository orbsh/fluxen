//! Pointer gestures shared by every view (ADR 0078).
//!
//! One input model covers mouse, pen and touch: Pointer Events already normalise the devices, so
//! components never carry a second "touch version". The only kinds that differ are *capabilities*:
//! a mouse can hover and drag at once, a finger scrolls before it drags. That split lives here,
//! once: [`PressDrag`] is the pure recognizer (press, slop, touch long-press, drag) and the rest of
//! this module is the thin DOM half — pointer capture, hit-testing a drop target and the page-level
//! hover registry the drop targets subscribe to.
//!
//! Native tests cover the recognizer; the browser half compiles everywhere and only runs under wasm.

use accrete::{Accrete, AccreteOps};
use leptos::prelude::{RwSignal, Set};
use send_wrapper::SendWrapper;
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::JsCast;

/// The per-source press slot: `SendWrapper` so handlers inside Leptos' `Send` reactive
/// closures can share the single-threaded state (same trick `Ctx::transport` uses).
pub type PressSlot = SendWrapper<Rc<RefCell<Option<PressDrag>>>>;

pub fn new_press_slot() -> PressSlot {
    SendWrapper::new(Rc::new(RefCell::new(None)))
}

/// How far a mouse may travel before a press is a drag (pixels).
pub const MOUSE_SLOP: f64 = 5.0;
/// How far a finger may travel before the press is a scroll attempt instead of a hold.
pub const TOUCH_SLOP: f64 = 8.0;
/// How long a finger rests before the press becomes a drag (milliseconds).
pub const LONG_PRESS_MS: f64 = 350.0;

/// What a move did to a press.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DragSignal {
    /// Still a press: no drag yet, no decision taken.
    None,
    /// The drag starts with this move (the first delta is not reported yet).
    Start,
    /// The drag continues: pointer delta since the previous report.
    Move(f64, f64),
    /// The press is not a drag (a finger moved before the hold, or it was cancelled).
    Cancel,
}

/// One pointer press, tracked from down to up. Pure data: the same state machine drives the frame,
/// the tree and the drop targets, and native tests can advance it without a browser.
#[derive(Debug, Clone)]
pub struct PressDrag {
    pub touch: bool,
    pub pointer_id: i32,
    pub start: (f64, f64),
    last: (f64, f64),
    started_at: f64,
    pub active: bool,
    pub cancelled: bool,
}

impl PressDrag {
    pub fn new(touch: bool, pointer_id: i32, x: f64, y: f64, now_ms: f64) -> Self {
        Self {
            touch,
            pointer_id,
            start: (x, y),
            last: (x, y),
            started_at: now_ms,
            active: false,
            cancelled: false,
        }
    }

    /// Feed a pointer position (and the clock): the recognizer answers whether the press is
    /// still pending, just became a drag, continues as one, or turned out to be a scroll.
    ///
    /// - Mouse/pen: any movement past [`MOUSE_SLOP`] starts the drag immediately.
    /// - Touch: moving past [`TOUCH_SLOP`] before the hold expires hands the gesture to the
    ///   browser (scroll); holding still past [`LONG_PRESS_MS`] starts the drag. Once started,
    ///   movement only counts from here on.
    pub fn moved(&mut self, x: f64, y: f64, now_ms: f64) -> DragSignal {
        if self.cancelled {
            return DragSignal::Cancel;
        }
        if self.active {
            let dx = x - self.last.0;
            let dy = y - self.last.1;
            self.last = (x, y);
            return DragSignal::Move(dx, dy);
        }
        let dx = x - self.start.0;
        let dy = y - self.start.1;
        let dist = (dx * dx + dy * dy).sqrt();
        if self.touch {
            if now_ms - self.started_at >= LONG_PRESS_MS {
                self.active = true;
                self.last = (x, y);
                return DragSignal::Start;
            }
            if dist > TOUCH_SLOP {
                self.cancelled = true;
                return DragSignal::Cancel;
            }
            DragSignal::None
        } else if dist > MOUSE_SLOP {
            self.active = true;
            self.last = (x, y);
            DragSignal::Start
        } else {
            DragSignal::None
        }
    }

    /// Is the drag in flight? A touch that moved past the slop (a scroll) cancelled it.
    pub fn is_dragging(&self) -> bool {
        self.active && !self.cancelled
    }

    /// The finger was lifted or the pointer cancelled before any movement: not a drag.
    pub fn release(&mut self) -> bool {
        self.active && !self.cancelled
    }

    /// Abort (pointercancel, second pointer, re-render).
    pub fn cancel(&mut self) {
        self.cancelled = true;
        self.active = false;
    }
}

/// A drop target's reactive half: whether this frame's cargo is acceptable, the highlight signal,
/// and the landing action. The gesture layer calls these while a pointer drag moves and ends.
pub struct DropHooks {
    accepts: Rc<dyn Fn(&Accrete) -> bool>,
    over: RwSignal<bool>,
    drop: Rc<dyn Fn(&Accrete)>,
}

thread_local! {
    static DROP_TARGETS: RefCell<HashMap<u64, Rc<DropHooks>>> = RefCell::new(HashMap::new());
    static NEXT_TOKEN: Cell<u64> = const { Cell::new(1) };
    static HOVER_TARGET: Cell<Option<u64>> = const { Cell::new(None) };
    static DRAG_GHOST: RefCell<Option<Ghost>> = const { RefCell::new(None) };
}

struct Ghost {
    el: web_sys::HtmlElement,
    off_x: f64,
    off_y: f64,
    touch: bool,
}

/// Lift a floating copy of the drag source under the pointer (ADR 0078). A finger covers the
/// thing it drags, so a touch ghost floats above the fingertip by a fixed lift; the source stays
/// in place (the cargo is still its own subtree on the wire) and the copy is removed on drop.
pub fn drag_ghost_begin(source: &web_sys::HtmlElement, x: f64, y: f64, touch: bool) {
    drag_ghost_end();
    let Some(body) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.body())
    else {
        return;
    };
    let Ok(cloned) = source.clone_node_with_deep(true) else {
        return;
    };
    let Ok(ghost) = cloned.dyn_into::<web_sys::HtmlElement>() else {
        return;
    };
    let root: &web_sys::Element = ghost.unchecked_ref();
    let _ = root.remove_attribute("id");
    if let Ok(list) = root.query_selector_all("[id]") {
        for i in 0..list.length() {
            if let Some(node) = list.item(i)
                && let Some(el) = node.dyn_ref::<web_sys::Element>()
            {
                let _ = el.remove_attribute("id");
            }
        }
    }
    let rect = source.get_bounding_client_rect();
    let off_x = (x - rect.left()).clamp(0.0, rect.width().max(1.0));
    let off_y = (y - rect.top()).clamp(0.0, rect.height().max(1.0));
    let style = ghost.style();
    let _ = style.set_property("position", "fixed");
    let _ = style.set_property("left", "0px");
    let _ = style.set_property("top", "0px");
    let _ = style.set_property("width", &format!("{}px", rect.width().max(1.0)));
    let _ = style.set_property("height", &format!("{}px", rect.height().max(1.0)));
    let _ = style.set_property("margin", "0");
    let _ = style.set_property("pointer-events", "none");
    let _ = style.set_property("z-index", "2147483647");
    let _ = style.set_property("opacity", "0.82");
    let _ = style.set_property("overflow", "hidden");
    let _ = style.set_property("border-radius", "var(--round, 8px)");
    let _ = style.set_property("box-shadow", "0 12px 32px rgba(0, 0, 0, 0.22)");
    let _ = root.set_attribute("aria-hidden", "true");
    let _ = root.set_attribute("data-drag-ghost", "");
    let _ = body.append_child(root);
    DRAG_GHOST.with(|slot| {
        *slot.borrow_mut() = Some(Ghost {
            el: ghost,
            off_x,
            off_y,
            touch,
        })
    });
    drag_ghost_move(x, y);
}

/// Move the floating copy with the pointer; on touch it sits a little above the fingertip so
/// what is being dragged and the drop target underneath are both visible.
pub fn drag_ghost_move(x: f64, y: f64) {
    let live = DRAG_GHOST.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|g| (g.el.clone(), g.off_x, g.off_y, g.touch))
    });
    let Some((el, off_x, off_y, touch)) = live else {
        return;
    };
    let lift = if touch { 28.0 } else { 0.0 };
    let style = el.style();
    let _ = style.set_property("left", &format!("{}px", x - off_x));
    let _ = style.set_property("top", &format!("{}px", y - off_y - lift));
}

/// Drop or cancel: the floating copy leaves the page.
pub fn drag_ghost_end() {
    let prev = DRAG_GHOST.with(|slot| slot.borrow_mut().take());
    if let Some(g) = prev
        && let Some(parent) = g.el.parent_node()
    {
        let _ = parent.remove_child(g.el.unchecked_ref::<web_sys::Node>());
    }
}

/// A renderer-internal monotonic token (DOM `data-*` markers, drop registrations). Never on the wire.
pub fn next_token() -> u64 {
    NEXT_TOKEN.with(|n| {
        let v = n.get();
        n.set(v + 1);
        v
    })
}

/// Register a frame drop target; the caller writes the returned token as `data-drop-token` on
/// its root element and unregisters on cleanup.
pub fn register_drop(
    accepts: Rc<dyn Fn(&Accrete) -> bool>,
    over: RwSignal<bool>,
    drop: Rc<dyn Fn(&Accrete)>,
) -> u64 {
    let token = next_token();
    DROP_TARGETS.with(|m| {
        m.borrow_mut().insert(
            token,
            Rc::new(DropHooks {
                accepts,
                over,
                drop,
            }),
        )
    });
    token
}

pub fn unregister_drop(token: u64) {
    DROP_TARGETS.with(|m| {
        m.borrow_mut().remove(&token);
    });
    if HOVER_TARGET.with(|c| c.get()) == Some(token) {
        HOVER_TARGET.with(|c| c.set(None));
    }
}

fn hooks(token: u64) -> Option<Rc<DropHooks>> {
    DROP_TARGETS.with(|m| m.borrow().get(&token).cloned())
}

/// The drop token under a viewport point, if the element under the pointer is a target.
fn hit_token(x: f64, y: f64) -> Option<u64> {
    let doc = web_sys::window()?.document()?;
    let el = doc.element_from_point(x as f32, y as f32)?;
    let hit = el.closest("[data-drop-token]").ok().flatten()?;
    hit.get_attribute("data-drop-token")?.parse::<u64>().ok()
}

fn eligible(x: f64, y: f64, cargo: &Accrete) -> Option<u64> {
    let token = hit_token(x, y)?;
    let h = hooks(token)?;
    (h.accepts)(cargo).then_some(token)
}

fn set_over(token: Option<u64>, on: bool) {
    if let Some(token) = token
        && let Some(h) = hooks(token)
    {
        h.over.set(on);
    }
}

/// Update the highlighted drop target for a drag in flight.
pub fn drag_hover(x: f64, y: f64, cargo: &Accrete) {
    let next = eligible(x, y, cargo);
    let prev = HOVER_TARGET.with(|c| c.replace(next));
    if prev != next {
        set_over(prev, false);
        set_over(next, true);
    }
}

/// The pointer was released: land the cargo on the target under the point, if it accepts it.
/// Returns true when a target took it (the caller still clears its own session).
pub fn drag_release(x: f64, y: f64, cargo: &Accrete) -> bool {
    let next = eligible(x, y, cargo);
    clear_hover();
    if let Some(token) = next
        && let Some(h) = hooks(token)
    {
        (h.drop)(cargo);
        return true;
    }
    false
}

/// Clear any drag highlight (pointer cancelled or a drag ended outside every target).
pub fn clear_hover() {
    let prev = HOVER_TARGET.with(|c| c.replace(None));
    set_over(prev, false);
}

/// Was this event aimed at a control that already owns the press (text box, button, link, tree
/// controls)? A drag must not swallow the first click or caret placement.
pub fn interactive_target(ev: &web_sys::PointerEvent) -> bool {
    let Some(el) = ev
        .target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
    else {
        return false;
    };
    el.closest("input, textarea, select, button, a, [contenteditable], .tree-twisty, .tree-check, .tree-delete")
        .ok()
        .flatten()
        .is_some()
}

/// One pointer event's pointer type is a finger (not a mouse/pen).
pub fn is_touch(ev: &web_sys::PointerEvent) -> bool {
    ev.pointer_type() == "touch"
}

/// The browser's monotonic-ish clock in milliseconds, the same time base for press deadlines.
pub fn now_ms() -> f64 {
    js_sys::Date::now()
}

/// A frame's successful drop emits the cargo's identity and tag on the target's sink; shared by
/// the pointer and legacy paths so both send the same shape.
pub fn cargo_payload(cargo: &Accrete, tag_of: impl Fn(&Accrete) -> Option<String>) -> Value {
    let mut data = serde_json::Map::new();
    if let Some(id) = cargo.get_id().as_deref().filter(|s| !s.is_empty()) {
        data.insert("id".into(), Value::String(id.to_string()));
    }
    if let Some(tag) = tag_of(cargo) {
        data.insert("tag".into(), Value::String(tag));
    }
    Value::Object(data)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    #[test]
    fn a_mouse_press_starts_dragging_after_the_slop() {
        let mut p = PressDrag::new(false, 1, 10.0, 10.0, 0.0);
        assert_eq!(p.moved(12.0, 10.0, 5.0), DragSignal::None);
        assert_eq!(p.moved(16.0, 10.0, 10.0), DragSignal::Start);
        assert!(p.is_dragging());
        assert_eq!(p.moved(20.0, 13.0, 15.0), DragSignal::Move(4.0, 3.0));
    }

    #[test]
    fn a_finger_that_swipes_early_is_a_scroll_not_a_drag() {
        let mut p = PressDrag::new(true, 2, 0.0, 0.0, 0.0);
        assert_eq!(p.moved(1.0, 2.0, 100.0), DragSignal::None);
        assert_eq!(p.moved(12.0, 0.0, 120.0), DragSignal::Cancel);
        assert!(!p.is_dragging());
        assert_eq!(p.moved(30.0, 0.0, 500.0), DragSignal::Cancel);
    }

    #[test]
    fn a_finger_held_past_the_long_press_starts_dragging() {
        let mut p = PressDrag::new(true, 3, 50.0, 50.0, 1000.0);
        assert_eq!(p.moved(51.0, 50.0, 1200.0), DragSignal::None);
        assert_eq!(p.moved(52.0, 50.0, 1360.0), DragSignal::Start);
        assert!(p.is_dragging());
        assert_eq!(p.moved(60.0, 55.0, 1400.0), DragSignal::Move(8.0, 5.0));
        assert!(p.release());
    }

    #[test]
    fn a_quick_tap_is_neither_a_drag_nor_a_cancel() {
        let mut p = PressDrag::new(true, 4, 0.0, 0.0, 0.0);
        assert_eq!(p.moved(1.0, 1.0, 50.0), DragSignal::None);
        assert!(!p.release());
    }
}
