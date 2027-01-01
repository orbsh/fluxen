//! Touch hold-to-edit (PLAN 66): a finger on a value row rests for a beat, an input
//! surface opens above the touch point, horizontal motion previews a new value, and lifting
//! commits it. The pointer-type read is per event (ADR 0079): a mouse or pen keeps today's
//! path untouched; only `pointerType == "touch"` enters this recognizer.
//!
//! The pure parts (hold deadline, slop, drag mapping) are unit-tested natively; the DOM half
//! below binds pointer events and the top-layer surface.

use crate::top_layer::{top_layer_hide, top_layer_show};
use leptos::attr::any_attribute::AnyAttribute;
use leptos::ev;
use leptos::prelude::*;
use send_wrapper::SendWrapper;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use wasm_bindgen::JsCast;

/// How long a finger rests before the edit surface opens and motion edits instead of scrolling.
pub const HOLD_MS: f64 = 250.0;
/// A finger that moves farther than this before [`HOLD_MS`] is scrolling, not holding.
pub const SLOP_PX: f64 = 8.0;
/// Gap between the touch point and the bottom of the surface opened above it.
pub const SURFACE_GAP: f64 = 12.0;
/// Keep the floating surface this far inside the viewport edges when the finger gets close.
pub const SURFACE_EDGE_MARGIN: f64 = 4.0;
/// Vertical travel that selects the next channel in a multi-dimensional value.
pub const CHANNEL_STEP_PX: f64 = 40.0;

/// What a move did to a pending or active touch edit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TouchSignal {
    /// Still waiting for the hold deadline; no decision yet.
    None,
    /// The hold became an edit (the anchor is now here, so the first delta is zero).
    Start,
    /// The edit continues: total pointer delta from the hold anchor.
    Move(f64, f64),
    /// The press was a scroll attempt, not a hold.
    Cancel,
}

/// One touch press tracked from down to lift. Pure data, unit-testable without a browser.
#[derive(Debug, Clone, Copy)]
pub struct TouchHold {
    pub pointer_id: i32,
    start: (f64, f64),
    anchor: (f64, f64),
    started_at: f64,
    active: bool,
    cancelled: bool,
}

impl TouchHold {
    pub fn new(pointer_id: i32, x: f64, y: f64, now_ms: f64) -> Self {
        Self {
            pointer_id,
            start: (x, y),
            anchor: (x, y),
            started_at: now_ms,
            active: false,
            cancelled: false,
        }
    }

    /// The hold deadline elapsed (timer or a move after it): become an edit at this point.
    /// Returns true only for the transition from pending to active.
    pub fn activate(&mut self, x: f64, y: f64) -> bool {
        if self.active || self.cancelled {
            return false;
        }
        self.active = true;
        self.anchor = (x, y);
        true
    }

    pub fn moved(&mut self, x: f64, y: f64, now_ms: f64) -> TouchSignal {
        if self.cancelled {
            return TouchSignal::Cancel;
        }
        if self.active {
            return TouchSignal::Move(x - self.anchor.0, y - self.anchor.1);
        }
        let dx = x - self.start.0;
        let dy = y - self.start.1;
        if now_ms - self.started_at >= HOLD_MS {
            self.activate(x, y);
            return TouchSignal::Start;
        }
        if (dx * dx + dy * dy).sqrt() > SLOP_PX {
            self.cancelled = true;
            return TouchSignal::Cancel;
        }
        TouchSignal::None
    }

    /// The lift: true only when an edit was active, which is the commit signal.
    pub fn release(&mut self) -> bool {
        self.active && !self.cancelled
    }

    pub fn cancel(&mut self) {
        self.cancelled = true;
        self.active = false;
    }

    pub fn start_point(&self) -> (f64, f64) {
        self.start
    }

    pub fn is_active(&self) -> bool {
        self.active && !self.cancelled
    }
}

/// Map a horizontal drag over `span` pixels to a bounded value. `step` quantizes against `min`
/// so a tick on a discrete interval lands on its declared values.
pub fn drag_value(origin: f64, dx: f64, span: f64, min: f64, max: f64, step: Option<f64>) -> f64 {
    let span = span.max(1.0);
    let raw = origin + dx / span * (max - min);
    let clamped = raw.clamp(min, max);
    match step.filter(|s| *s > 0.0) {
        Some(step) => (min + ((clamped - min) / step).round() * step).clamp(min, max),
        None => clamped,
    }
}

/// Unbounded numeric stepper: one unit per `per_step` pixels, rounded to whole steps while
/// keeping any fraction the value already had.
pub fn drag_steps(origin: f64, dx: f64, per_step: f64) -> f64 {
    origin + (dx / per_step.max(1.0)).round()
}

/// Multi-dimensional edit: vertical travel selects a channel (wrapping), horizontal travel
/// changes that channel inside `[min, max]`.
pub fn drag_channel(
    origin: f64,
    dx: f64,
    dy: f64,
    span: f64,
    min: f64,
    max: f64,
    channels: usize,
) -> (usize, f64) {
    let channel = if channels <= 1 {
        0
    } else {
        (dy / CHANNEL_STEP_PX).round().rem_euclid(channels as f64) as usize
    };
    let span = span.max(1.0);
    let value = (origin + dx / span * (max - min)).clamp(min, max);
    (channel, value)
}

/// Which axis a movement belongs to under the 45-degree diagonal boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragAxis {
    /// Within ±45° of horizontal (including the diagonal itself).
    Horizontal,
    /// Steeper than 45°: within ±45° of vertical.
    Vertical,
}

/// Classify one movement vector with the 45-degree diagonal boundaries. The horizontal wedge is
/// `|dx| >= |dy|`; the vertical wedge is the rest. A per-event delta keeps a horizontal drag
/// stable even when the finger drifts vertically between samples.
pub fn drag_axis(dx: f64, dy: f64) -> DragAxis {
    if dx.abs() >= dy.abs() {
        DragAxis::Horizontal
    } else {
        DragAxis::Vertical
    }
}

/// Accumulate vertical travel and advance the active channel one step per `step` pixels,
/// wrapping at both ends. The leftover distance stays in `accum` so a slow drag feels continuous.
pub fn advance_channel(
    active: usize,
    accum: f64,
    dy: f64,
    step: f64,
    channels: usize,
) -> (usize, f64) {
    if channels <= 1 {
        return (0, 0.0);
    }
    let step = step.max(1.0);
    let mut total = accum + dy;
    let mut shift = 0i32;
    while total >= step {
        total -= step;
        shift += 1;
    }
    while total <= -step {
        total += step;
        shift -= 1;
    }
    let next = (active as i32 + shift).rem_euclid(channels as i32) as usize;
    (next, total)
}

/// Place a floating preview surface above the touch point without letting it leave the
/// viewport: horizontally centred on the finger, vertically 12 px above it, then clamped to
/// the viewport edges. Returns the surface's top-left corner in fixed coordinates.
pub fn place_surface(
    point_x: f64,
    point_y: f64,
    width: f64,
    height: f64,
    view_width: f64,
    view_height: f64,
) -> (f64, f64) {
    let margin = SURFACE_EDGE_MARGIN;
    let max_left = (view_width - width - margin).max(margin);
    let max_top = (view_height - height - margin).max(margin);
    let left = (point_x - width / 2.0).clamp(margin, max_left);
    let top = (point_y - SURFACE_GAP - height).clamp(margin, max_top);
    (left, top)
}

/// Callbacks from the recognizer into a widget.
#[derive(Clone)]
pub struct TouchHooks {
    /// Opening the edit: snapshot the current value/terms.
    pub start: Arc<dyn Fn() + Send + Sync>,
    /// Editing: total horizontal and vertical delta from the hold anchor.
    pub delta: Arc<dyn Fn(f64, f64) + Send + Sync>,
    /// Lift: commit the preview.
    pub commit: Arc<dyn Fn() + Send + Sync>,
    /// Cancel/pointercancel: restore the read shape and drop the preview.
    pub cancel: Arc<dyn Fn() + Send + Sync>,
}

type HoldSlot = SendWrapper<Rc<RefCell<Option<TouchHold>>>>;
type TimerSlot = SendWrapper<Rc<RefCell<Option<leptos::leptos_dom::helpers::TimeoutHandle>>>>;

/// Shared state for one editable row: is the surface up, where the finger landed, and a
/// one-shot click suppressor so a committed hold does not also count as a click on the row.
#[derive(Clone, Copy)]
pub struct TouchState {
    pub active: RwSignal<bool>,
    pub point: RwSignal<Option<(f64, f64)>>,
    pub suppress_click: RwSignal<bool>,
    /// A finger is currently down on this row (pending or editing); hover/focus handlers read it
    /// so the compatibility mouse events a touch lift synthesizes cannot open a pointer surface.
    pub pressed: RwSignal<bool>,
}

impl TouchState {
    pub fn new() -> Self {
        Self {
            active: RwSignal::new(false),
            point: RwSignal::new(None),
            suppress_click: RwSignal::new(false),
            pressed: RwSignal::new(false),
        }
    }

    /// True once after a committed gesture, so the component's click handler can swallow the
    /// compatibility click the browser sends after a touch lift.
    pub fn take_click(&self) -> bool {
        if self.suppress_click.get_untracked() {
            self.suppress_click.set(false);
            true
        } else {
            false
        }
    }
}

impl Default for TouchState {
    fn default() -> Self {
        Self::new()
    }
}

/// The six pointer attributes a hold-to-edit wrapper carries. `ignore` is a selector whose
/// descendants keep their own touch behaviour (buttons, the open colour panel, ...).
pub fn attrs(
    state: TouchState,
    hooks: TouchHooks,
    enabled: Arc<dyn Fn() -> bool + Send + Sync>,
    ignore: Option<&'static str>,
) -> (
    AnyAttribute,
    AnyAttribute,
    AnyAttribute,
    AnyAttribute,
    AnyAttribute,
    AnyAttribute,
) {
    let hold: HoldSlot = SendWrapper::new(Rc::new(RefCell::new(None)));
    let timer: TimerSlot = SendWrapper::new(Rc::new(RefCell::new(None)));
    let clear_timer = |timer: &TimerSlot| {
        if let Some(handle) = timer.borrow_mut().take() {
            handle.clear();
        }
    };

    let on_down = {
        let (hold, timer, hooks) = (hold.clone(), timer.clone(), hooks.clone());
        leptos::ev::on(ev::pointerdown, move |ev: web_sys::PointerEvent| {
            if ev.pointer_type() != "touch" || !(enabled)() {
                return;
            }
            if hold.borrow().is_some() {
                return;
            }
            if let Some(selector) = ignore
                && let Some(target) = ev
                    .target()
                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                && target.closest(selector).ok().flatten().is_some()
            {
                return;
            }
            let Some(el) = ev
                .current_target()
                .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
            else {
                return;
            };
            let _ = el.set_pointer_capture(ev.pointer_id());
            state.suppress_click.set(false);
            state.pressed.set(true);
            let x = ev.client_x() as f64;
            let y = ev.client_y() as f64;
            *hold.borrow_mut() = Some(TouchHold::new(
                ev.pointer_id(),
                x,
                y,
                crate::gesture::now_ms(),
            ));
            clear_timer(&timer);
            let tx = x;
            let ty = y;
            let (hold2, timer2, state2, hooks2) =
                (hold.clone(), timer.clone(), state.clone(), hooks.clone());
            if let Ok(handle) = leptos::leptos_dom::helpers::set_timeout_with_handle(
                move || {
                    if let Ok(mut open) = timer2.try_borrow_mut() {
                        open.take();
                    }
                    let changed = {
                        let mut guard = hold2.borrow_mut();
                        guard
                            .as_mut()
                            .map(|st| st.activate(tx, ty))
                            .unwrap_or(false)
                    };
                    if changed {
                        state2.active.set(true);
                        state2.point.set(Some((tx, ty)));
                        (hooks2.start)();
                    }
                },
                std::time::Duration::from_millis(HOLD_MS as u64),
            ) && let Ok(mut open) = timer.try_borrow_mut()
            {
                *open = Some(handle);
            }
        })
    };

    let on_move = {
        let (hold, timer, state, hooks) =
            (hold.clone(), timer.clone(), state.clone(), hooks.clone());
        leptos::ev::on(ev::pointermove, move |ev: web_sys::PointerEvent| {
            let x = ev.client_x() as f64;
            let y = ev.client_y() as f64;
            let signal = {
                let mut guard = hold.borrow_mut();
                let Some(st) = guard.as_mut() else {
                    return;
                };
                if st.pointer_id != ev.pointer_id() {
                    return;
                }
                st.moved(x, y, crate::gesture::now_ms())
            };
            match signal {
                TouchSignal::None => {}
                TouchSignal::Start => {
                    clear_timer(&timer);
                    state.active.set(true);
                    state.point.set(Some((x, y)));
                    (hooks.start)();
                }
                TouchSignal::Move(dx, dy) => {
                    // The preview surface is anchored above the finger and follows every move;
                    // the gesture keeps the card out of the finger's occlusion area.
                    state.point.set(Some((x, y)));
                    (hooks.delta)(dx, dy);
                }
                TouchSignal::Cancel => {
                    clear_timer(&timer);
                    {
                        let mut guard = hold.borrow_mut();
                        if let Some(st) = guard.as_mut() {
                            st.cancel();
                        }
                        *guard = None;
                    }
                    state.pressed.set(false);
                    if state.active.get_untracked() {
                        state.active.set(false);
                        state.point.set(None);
                        (hooks.cancel)();
                    }
                    if let Some(el) = ev
                        .current_target()
                        .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
                    {
                        let _ = el.release_pointer_capture(ev.pointer_id());
                    }
                }
            }
        })
    };

    let on_up = {
        let (hold, timer, state, hooks) =
            (hold.clone(), timer.clone(), state.clone(), hooks.clone());
        leptos::ev::on(ev::pointerup, move |ev: web_sys::PointerEvent| {
            let pointer_id = ev.pointer_id();
            let committed = {
                let mut guard = hold.borrow_mut();
                let Some(st) = guard.as_mut() else {
                    return;
                };
                if st.pointer_id != pointer_id {
                    return;
                }
                let active = st.release();
                *guard = None;
                active
            };
            clear_timer(&timer);
            state.pressed.set(false);
            if let Some(el) = ev
                .current_target()
                .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
            {
                let _ = el.release_pointer_capture(pointer_id);
            }
            if committed {
                state.active.set(false);
                state.point.set(None);
                state.suppress_click.set(true);
                (hooks.commit)();
            }
        })
    };

    let on_cancel = {
        let (hold, timer, state, hooks) =
            (hold.clone(), timer.clone(), state.clone(), hooks.clone());
        leptos::ev::on(ev::pointercancel, move |ev: web_sys::PointerEvent| {
            let pointer_id = ev.pointer_id();
            let active = {
                let mut guard = hold.borrow_mut();
                let Some(st) = guard.as_mut() else {
                    return;
                };
                if st.pointer_id != pointer_id {
                    return;
                }
                let active = st.is_active();
                st.cancel();
                *guard = None;
                active
            };
            clear_timer(&timer);
            state.pressed.set(false);
            if active {
                state.active.set(false);
                state.point.set(None);
                (hooks.cancel)();
            }
        })
    };

    let on_touch = {
        let hold = hold.clone();
        leptos::ev::on(ev::touchmove, move |ev: web_sys::TouchEvent| {
            if hold.borrow().as_ref().is_some_and(|st| st.is_active()) {
                ev.prevent_default();
            }
        })
    };

    let on_menu = {
        let hold = hold.clone();
        leptos::ev::on(ev::contextmenu, move |ev: web_sys::MouseEvent| {
            if hold.borrow().is_some() {
                ev.prevent_default();
            }
        })
    };

    let cleanup_hold = hold.clone();
    let cleanup_timer = timer.clone();
    on_cleanup(move || {
        clear_timer(&cleanup_timer);
        *cleanup_hold.borrow_mut() = None;
        state.pressed.set(false);
    });

    (
        on_down.into_any_attr(),
        on_move.into_any_attr(),
        on_up.into_any_attr(),
        on_cancel.into_any_attr(),
        on_touch.into_any_attr(),
        on_menu.into_any_attr(),
    )
}

/// Stop a native range input inside `root` from taking its own default action on a touch
/// contact. A touchstart capture listener disables just the range for the length of the touch
/// (button/scroll behaviour is untouched, so a vertical swipe still scrolls the list); the
/// row-wide recognizer owns the value until lift.
pub fn guard_native_range(root: NodeRef<leptos::html::Div>) {
    use wasm_bindgen::closure::Closure;

    let release = move || {
        let Some(el) = root.get_untracked() else {
            return;
        };
        let Ok(list) = el.query_selector_all("input[type=\"range\"][data-touch-guard]") else {
            return;
        };
        for i in 0..list.length() {
            if let Some(node) = list.item(i)
                && let Some(input) = node.dyn_ref::<web_sys::HtmlInputElement>()
            {
                input.remove_attribute("data-touch-guard").ok();
                input.set_disabled(false);
            }
        }
    };
    Effect::new(move |_| {
        let Some(el) = root.get_untracked() else {
            return;
        };
        let capture = {
            let options = web_sys::AddEventListenerOptions::new();
            options.set_capture(true);
            options
        };
        let release_for_event = move || release();
        let on_event = Closure::<dyn FnMut(web_sys::Event)>::new(move |ev: web_sys::Event| {
            if ev.type_() == "touchstart" {
                let Some(target) = ev
                    .target()
                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                else {
                    return;
                };
                let Ok(Some(input)) = target.closest("input[type=\"range\"]") else {
                    return;
                };
                let Some(input) = input.dyn_ref::<web_sys::HtmlInputElement>() else {
                    return;
                };
                input.set_attribute("data-touch-guard", "").ok();
                input.set_disabled(true);
            } else {
                release_for_event();
            }
        });
        for event in [
            "touchstart",
            "touchend",
            "touchcancel",
            "pointerup",
            "pointercancel",
        ] {
            el.add_event_listener_with_callback_and_add_event_listener_options(
                event,
                on_event.as_ref().unchecked_ref(),
                &capture,
            )
            .ok();
        }
        // The listener lives as long as the row itself (the element is dropped with its view);
        // cleanup removes the listener before the closure is forgotten.
        let on_event = SendWrapper::new(Rc::new(RefCell::new(Some(on_event))));
        let el_for_cleanup = el.clone();
        on_cleanup(move || {
            if let Some(c) = on_event.borrow_mut().take() {
                for event in [
                    "touchstart",
                    "touchend",
                    "touchcancel",
                    "pointerup",
                    "pointercancel",
                ] {
                    let _ = el_for_cleanup
                        .remove_event_listener_with_callback(event, c.as_ref().unchecked_ref());
                }
            }
        });
    });
}

fn surface_with(state: TouchState, body: AnyView) -> AnyView {
    let root = NodeRef::<leptos::html::Div>::new();
    let size = RwSignal::new((0.0, 0.0));
    Effect::new(move |_| {
        let Some(el) = root.get_untracked() else {
            return;
        };
        if state.active.get() {
            top_layer_show(&el);
            let rect = el.get_bounding_client_rect();
            if rect.width() > 0.0 || rect.height() > 0.0 {
                size.set((rect.width(), rect.height()));
            }
        } else {
            top_layer_hide(&el);
        }
    });
    leptos::html::div()
        .class("touch-surface")
        .attr("popover", "manual")
        .attr("data-touch-surface", "")
        .style(move || {
            let (x, y) = state.point.get().unwrap_or((0.0, 0.0));
            let (w, h) = size.get();
            let (view_w, view_h) = web_sys::window()
                .map(|win| {
                    (
                        win.inner_width()
                            .ok()
                            .and_then(|v| v.as_f64())
                            .unwrap_or(0.0),
                        win.inner_height()
                            .ok()
                            .and_then(|v| v.as_f64())
                            .unwrap_or(0.0),
                    )
                })
                .unwrap_or((0.0, 0.0));
            let (left, top) = place_surface(x, y, w, h, view_w, view_h);
            format!(
                "position: fixed; inset: auto; left: {left}px; top: {top}px; \
                 margin: 0; border: 0; padding: 0; background: transparent; overflow: visible; \
                 pointer-events: none;"
            )
        })
        .node_ref(root)
        .child(body)
        .into_any()
}

/// The compact top-layer surface above the finger (slider/stepper). It never enters the row's
/// layout, so the read shape (number, swatch, literal) keeps its rect while the surface is open.
pub fn surface(state: TouchState, body: AnyView) -> AnyView {
    surface_with(
        state,
        leptos::html::div()
            .class("touch-surface-card")
            .child(body)
            .into_any(),
    )
}

/// The bare top-layer host for a control that brings its own card (the colour panel).
pub fn surface_bare(state: TouchState, body: AnyView) -> AnyView {
    surface_with(state, body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finger_resting_past_the_hold_becomes_an_edit_without_a_jump() {
        let mut hold = TouchHold::new(1, 100.0, 100.0, 1000.0);
        assert_eq!(hold.moved(101.0, 100.0, 1100.0), TouchSignal::None);
        assert!(hold.activate(100.0, 100.0));
        assert_eq!(
            hold.moved(130.0, 108.0, 1300.0),
            TouchSignal::Move(30.0, 8.0)
        );
        assert!(hold.release());
    }

    #[test]
    fn a_move_at_the_deadline_activates_at_that_point() {
        let mut hold = TouchHold::new(2, 10.0, 10.0, 0.0);
        assert_eq!(hold.moved(12.0, 10.0, 300.0), TouchSignal::Start);
        assert_eq!(hold.moved(22.0, 10.0, 320.0), TouchSignal::Move(10.0, 0.0));
    }

    #[test]
    fn a_swipe_before_the_hold_is_scroll_and_cancels() {
        let mut hold = TouchHold::new(3, 0.0, 0.0, 0.0);
        assert_eq!(hold.moved(9.0, 0.0, 50.0), TouchSignal::Cancel);
        assert!(!hold.is_active());
        assert!(!hold.release());
        assert!(!hold.activate(0.0, 0.0));
    }

    #[test]
    fn a_quick_tap_never_activates() {
        let mut hold = TouchHold::new(4, 0.0, 0.0, 0.0);
        assert_eq!(hold.moved(1.0, 1.0, 100.0), TouchSignal::None);
        assert!(!hold.release());
        assert_eq!(hold.start_point(), (0.0, 0.0));
    }

    #[test]
    fn a_bounded_drag_maps_the_row_and_honours_the_step() {
        assert!((drag_value(20.0, 50.0, 100.0, 0.0, 100.0, None) - 70.0).abs() < 1e-9);
        assert_eq!(drag_value(2.0, 100.0, 100.0, 0.0, 10.0, Some(1.0)), 10.0);
        assert_eq!(drag_value(5.0, -1000.0, 100.0, 0.0, 10.0, Some(2.0)), 0.0);
        assert_eq!(drag_value(1.0, 9.0, 100.0, 0.0, 10.0, Some(1.0)), 2.0);
    }

    #[test]
    fn a_stepper_drag_moves_by_whole_steps() {
        assert_eq!(drag_steps(3.0, 0.0, 10.0), 3.0);
        assert_eq!(drag_steps(3.0, 24.0, 10.0), 5.0);
        assert_eq!(drag_steps(3.5, 16.0, 10.0), 5.5);
        assert_eq!(drag_steps(3.0, -40.0, 10.0), -1.0);
    }

    #[test]
    fn the_diagonal_boundaries_split_motion_into_horizontal_and_vertical() {
        assert_eq!(drag_axis(10.0, 4.0), DragAxis::Horizontal);
        assert_eq!(drag_axis(-10.0, 4.0), DragAxis::Horizontal);
        assert_eq!(drag_axis(4.0, 10.0), DragAxis::Vertical);
        assert_eq!(drag_axis(10.0, 10.0), DragAxis::Horizontal);
        assert_eq!(drag_axis(-9.0, 10.0), DragAxis::Vertical);
        assert_eq!(drag_axis(0.0, 0.0), DragAxis::Horizontal);
    }

    #[test]
    fn the_floating_surface_stays_inside_the_viewport() {
        // Centred above the finger when there is room.
        let (left, top) = place_surface(390.0, 143.0, 243.0, 118.0, 780.0, 493.0);
        assert!((left - 268.5).abs() < 0.001);
        assert!((top - 13.0).abs() < 0.001);
        // Near the edges the surface pins to the viewport margin instead of leaving the screen.
        let (left, _) = place_surface(20.0, 300.0, 180.0, 40.0, 780.0, 493.0);
        assert_eq!(left, SURFACE_EDGE_MARGIN);
        let (left, _) = place_surface(770.0, 300.0, 180.0, 40.0, 780.0, 493.0);
        assert_eq!(left, 780.0 - 180.0 - SURFACE_EDGE_MARGIN);
        let (_, top) = place_surface(200.0, 20.0, 180.0, 80.0, 780.0, 493.0);
        assert_eq!(top, SURFACE_EDGE_MARGIN);
    }

    #[test]
    fn vertical_travel_advances_channels_and_wraps_with_leftover() {
        assert_eq!(advance_channel(0, 0.0, 45.0, 40.0, 3), (1, 5.0));
        assert_eq!(advance_channel(0, 0.0, -45.0, 40.0, 3), (2, -5.0));
        assert_eq!(advance_channel(2, 5.0, -95.0, 40.0, 3), (0, -10.0));
        assert_eq!(advance_channel(1, 0.0, 10.0, 40.0, 3), (1, 10.0));
    }

    #[test]
    fn a_two_dimensional_gesture_wraps_channels_and_edits_the_active_one() {
        let (channel, value) = drag_channel(0.7, 50.0, 0.0, 100.0, 0.0, 1.0, 3);
        assert_eq!(channel, 0);
        assert!((value - 1.0).abs() < 1e-9);
        let (channel, value) = drag_channel(0.1, 0.0, 40.0, 100.0, 0.0, 0.4, 3);
        assert_eq!(channel, 1);
        assert!((value - 0.1).abs() < 1e-9);
        let (channel, _) = drag_channel(0.0, 0.0, -40.0, 100.0, 0.0, 360.0, 3);
        assert_eq!(channel, 2);
    }
}
