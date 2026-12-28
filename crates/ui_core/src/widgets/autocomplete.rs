//! ADR 0107: the candidate picker inside an input's template.
//!
//! An `input` renders its `children` template synchronously (ADR 0082). While that render runs, the
//! input installs an [`Autocomplete`] cell in a thread-local scope; a menu `picker` rendered inside
//! the template registers a [`PickerDriver`] into the cell and reads the same cell's `accept`
//! callback. The input's own key handler then drives that picker from Tab / Shift+Tab / Enter while
//! the DOM focus stays in the editable control. This is a client-side seam only — nothing on the
//! wire changes.

use std::cell::RefCell;
use std::sync::{Arc, Mutex};

/// What a picker inside an input template exposes to the input's keyboard handler.
#[derive(Clone)]
pub(crate) struct PickerDriver {
    pub has_rows: Arc<dyn Fn() -> bool + Send + Sync>,
    pub move_by: Arc<dyn Fn(i32) + Send + Sync>,
    pub has_active: Arc<dyn Fn() -> bool + Send + Sync>,
    pub choose_active: Arc<dyn Fn() + Send + Sync>,
    pub clear_active: Arc<dyn Fn() + Send + Sync>,
}

/// The input-side half of the seam: accept a row's label as the input value, and the slot the
/// template picker fills with its driver once it renders.
#[derive(Clone)]
pub(crate) struct Autocomplete {
    pub accept: Arc<dyn Fn(&str) + Send + Sync>,
    pub driver: Arc<Mutex<Option<PickerDriver>>>,
}

impl Autocomplete {
    pub(crate) fn with_driver<T>(&self, f: impl FnOnce(&PickerDriver) -> T) -> Option<T> {
        let guard = self.driver.lock().ok()?;
        let driver = guard.as_ref()?;
        Some(f(driver))
    }
}

thread_local! {
    static ACTIVE: RefCell<Option<Autocomplete>> = const { RefCell::new(None) };
}

/// Restores the previous scope on drop, so a nested input does not leak its cell to a sibling.
pub(crate) struct AutoScope(Option<Autocomplete>);

impl Drop for AutoScope {
    fn drop(&mut self) {
        ACTIVE.with(|slot| {
            *slot.borrow_mut() = self.0.take();
        });
    }
}

/// Enter a template render with `auto` as the current candidate cell.
pub(crate) fn enter(auto: Autocomplete) -> AutoScope {
    let prev = ACTIVE.with(|slot| slot.borrow_mut().replace(auto));
    AutoScope(prev)
}

/// The cell installed by the input that is rendering template children, if any.
pub(crate) fn current() -> Option<Autocomplete> {
    ACTIVE.with(|slot| slot.borrow().clone())
}
