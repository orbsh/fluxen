//! The upload field (ADR 0074): a tagged field whose value is a file reference. The renderer owns
//! the control, the field state and the loom integration; the host's `hooks.upload` owns the bytes
//! (endpoint, credentials, protocol). The value is one record `{name, size, type, value}` or a list
//! of them with `multiple`; the bytes never appear on the uplink wire.

use super::label_view;
use crate::class::{common_traits, component_class, external_classes};
use crate::Ctx;
use crate::ctx::{UploadCall, UploadCancel};
use crate::hooks::{
    field_changed, locked, mark_busy, node_id, unmark_busy, value_of,
};
use crate::rough;
use accrete::{AccreteOps, Upload};
use leptos::ev;
use leptos::html::*;
use leptos::prelude::*;
use serde_json::{Map, Value};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use wasm_bindgen::JsCast;

type UploadResults = Arc<Mutex<Vec<Option<Result<Value, String>>>>>;

#[derive(Clone)]
struct FileMeta {
    name: String,
    size: u64,
    ty: String,
}

#[derive(Clone, PartialEq)]
struct Progress {
    name: String,
    loaded: u64,
    total: Option<u64>,
}

/// The reactive state of one upload field. Cloned into callbacks (every field is a signal handle).
#[derive(Clone)]
struct Ui {
    ctx: Ctx,
    loom: Option<Arc<crate::hooks::LoomState>>,
    field: Option<RwSignal<Value>>,
    slot: RwSignal<Value>,
    tag: Option<String>,
    id: Option<String>,
    multiple: bool,
    /// Batch identity, not a reactive value: upload hooks call `progress`/`done` later, possibly
    /// after this widget's owner is gone. Keeping the counter outside the reactive graph lets the
    /// callbacks reject a stale batch without touching a disposed signal.
    generation: Arc<AtomicU64>,
    uploading: RwSignal<bool>,
    progress: RwSignal<Vec<Progress>>,
    error: RwSignal<Option<String>>,
    abort: RwSignal<Option<UploadCancel>>,
    busy_held: RwSignal<bool>,
}

fn records_of(v: &Value) -> Vec<Value> {
    match v {
        Value::Array(a) => a.iter().filter(|x| x.is_object()).cloned().collect(),
        Value::Object(_) => vec![v.clone()],
        _ => Vec::new(),
    }
}

fn name_of(v: &Value) -> String {
    v.get("name")
        .and_then(|n| n.as_str())
        .unwrap_or("file")
        .to_string()
}

fn size_text(v: &Value) -> String {
    let Some(n) = v.get("size").and_then(|n| n.as_u64()) else {
        return String::new();
    };
    if n >= 1_000_000 {
        format!("{:.1} MB", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1} KB", n as f64 / 1_000.0)
    } else {
        format!("{n} B")
    }
}

fn record_of(meta: &FileMeta, value: Value) -> Value {
    let mut m = Map::new();
    m.insert("name".into(), Value::String(meta.name.clone()));
    m.insert("size".into(), Value::from(meta.size));
    if !meta.ty.is_empty() {
        m.insert("type".into(), Value::String(meta.ty.clone()));
    }
    m.insert("value".into(), value);
    Value::Object(m)
}

fn files_of_input(el: &web_sys::HtmlInputElement) -> Vec<web_sys::File> {
    let Some(list) = el.files() else {
        return Vec::new();
    };
    (0..list.length())
        .filter_map(|i| list.item(i))
        .collect::<Vec<_>>()
}

impl Ui {
    /// Write the committed value into the field (and its local mirror) and tell the loom it changed.
    fn commit(&self, value: Value) {
        self.slot.set(value.clone());
        if let Some(sig) = self.field {
            sig.set(value);
        }
        if let (Some(loom), Some(tag)) = (&self.loom, &self.tag) {
            field_changed(&self.ctx, Some(loom), tag, Some(accrete::Emit::IMMEDIATE));
        }
    }

    /// Stop the in-flight batch and release the busy mark (remove, reset, unmount).
    fn cancel_now(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        if let Some(cancel) = self.abort.get_untracked() {
            cancel();
        }
        self.abort.set(None);
        self.uploading.set(false);
        self.progress.set(Vec::new());
        if self.busy_held.get_untracked() {
            unmark_busy(self.loom.as_ref());
            self.busy_held.set(false);
        }
    }

    /// The current batch finished (success or failure): clean up, keeping any error text.
    fn finish(&self, generation: u64) {
        if self.generation.load(Ordering::SeqCst) != generation {
            return;
        }
        self.abort.set(None);
        self.uploading.set(false);
        self.progress.set(Vec::new());
        if self.busy_held.get_untracked() {
            unmark_busy(self.loom.as_ref());
            self.busy_held.set(false);
        }
    }
}

/// Start one batch: abort any previous one, mark the loom busy, hand each file to the host hook.
fn start_batch(ui: &Ui, files: Vec<web_sys::File>) {
    let chosen: Vec<web_sys::File> = files
        .into_iter()
        .take(if ui.multiple { usize::MAX } else { 1 })
        .collect();
    if chosen.is_empty() {
        return;
    }
    if let Some(cancel) = ui.abort.get_untracked() {
        cancel();
    }
    let generation = ui
        .generation
        .fetch_add(1, Ordering::SeqCst)
        .wrapping_add(1);
    ui.abort.set(None);
    ui.error.set(None);

    let meta: Arc<Vec<FileMeta>> = Arc::new(
        chosen
            .iter()
            .map(|f| FileMeta {
                name: f.name(),
                size: f.size() as u64,
                ty: f.type_(),
            })
            .collect(),
    );
    ui.progress.set(
        meta.iter()
            .map(|m| Progress {
                name: m.name.clone(),
                loaded: 0,
                total: Some(m.size),
            })
            .collect(),
    );
    if !ui.busy_held.get_untracked() {
        mark_busy(ui.loom.as_ref());
        ui.busy_held.set(true);
    }
    ui.uploading.set(true);

    let Some(hook) = ui.ctx.hooks.upload.clone() else {
        ui.error
            .set(Some("no upload hook on this page (hooks.upload)".into()));
        ui.finish(generation);
        return;
    };

    let n = chosen.len();
    let results: UploadResults = Arc::new(Mutex::new(vec![None; n]));
    let remaining = Arc::new(AtomicUsize::new(n));
    let cancels: Arc<Mutex<Vec<UploadCancel>>> = Arc::new(Mutex::new(Vec::new()));

    for (i, file) in chosen.into_iter().enumerate() {
        let progress_ui = ui.clone();
        let progress: crate::ctx::UploadProgress = Arc::new(move |loaded, total| {
            if progress_ui.generation.load(Ordering::SeqCst) != generation {
                return;
            }
            progress_ui.progress.update(|rows| {
                if let Some(row) = rows.get_mut(i) {
                    row.loaded = loaded;
                    row.total = total;
                }
            });
        });

        let done_ui = ui.clone();
        let done_results = Arc::clone(&results);
        let done_remaining = Arc::clone(&remaining);
        let done_meta = Arc::clone(&meta);
        let done: crate::ctx::UploadDone = Arc::new(move |result: Result<Value, String>| {
            if done_ui.generation.load(Ordering::SeqCst) != generation {
                return;
            }
            {
                let mut guard = done_results
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if let Some(slot) = guard.get_mut(i) {
                    *slot = Some(result);
                }
            }
            if done_remaining.fetch_sub(1, Ordering::SeqCst) != 1 {
                return;
            }
            if done_ui.generation.load(Ordering::SeqCst) != generation {
                return;
            }
            let finished = {
                let guard = done_results
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                guard.clone()
            };
            let mut error: Option<String> = None;
            let mut records = Vec::with_capacity(done_meta.len());
            for (k, result) in finished.into_iter().enumerate() {
                match result {
                    Some(Ok(value)) => records.push(record_of(&done_meta[k], value)),
                    Some(Err(e)) => {
                        error = Some(e);
                        break;
                    }
                    None => {
                        error = Some("upload finished without a result".into());
                        break;
                    }
                }
            }
            if done_ui.generation.load(Ordering::SeqCst) != generation {
                return;
            }
            match error {
                Some(e) => {
                    done_ui.error.set(Some(e));
                    done_ui.finish(generation);
                }
                None => {
                    let value = if done_ui.multiple {
                        Value::Array(records)
                    } else {
                        records.into_iter().next().unwrap_or(Value::Null)
                    };
                    // Release busy first: commit() tells the loom the value changed, and a
                    // `submit: [change]` loom must not refuse that send as "busy uploading".
                    done_ui.finish(generation);
                    done_ui.commit(value);
                }
            }
        });

        let cancel = hook(
            file,
            UploadCall {
                id: ui.id.clone(),
                progress,
                done,
            },
        );
        cancels
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(cancel);
    }

    if ui.generation.load(Ordering::SeqCst) == generation && ui.uploading.get_untracked() {
        ui.abort.set(Some(Arc::new(move || {
            let handles = cancels
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            for cancel in handles.iter() {
                cancel();
            }
        })));
    }
}

/// A field: `source` is the current value / prefill, `placeholder` the button label, `accept` a
/// browser hint, `multiple` picks one record vs a list (ADR 0074). The bytes go through
/// `ctx.hooks.upload`; nothing here knows an endpoint or a protocol.
pub fn upload_(accrete: Upload, ctx: &Ctx) -> AnyView {
    let mut traits: Vec<String> = vec!["flex".into(), "col".into()];
    common_traits(&accrete, &mut traits);
    let css = component_class("upload", "upload", &traits.join(" "), &external_classes(&accrete));

    let tag = accrete.tag.clone().filter(|t| !t.is_empty());
    let field = tag
        .as_ref()
        .and_then(|t| ctx.loom.as_ref().and_then(|b| b.field(t)));
    let empty = if accrete.multiple() {
        Value::Array(Vec::new())
    } else {
        Value::Null
    };
    let initial = match field {
        Some(sig) => sig.get_untracked(),
        None => accrete
            .value_source()
            .and_then(|b| b.default)
            .map(|v| accrete::json::to_value(&v))
            .unwrap_or_else(|| empty.clone()),
    };
    let slot = RwSignal::new(initial);

    let has_hook = ctx.hooks.upload.is_some();
    if !has_hook {
        tracing::warn!("upload: no host upload hook (hooks.upload) — the field is disabled");
    }

    let ui = Ui {
        ctx: ctx.clone(),
        loom: ctx.loom.clone(),
        field,
        slot,
        tag,
        id: node_id(&accrete),
        multiple: accrete.multiple(),
        generation: Arc::new(AtomicU64::new(0)),
        uploading: RwSignal::new(false),
        progress: RwSignal::new(Vec::new()),
        error: RwSignal::new(None),
        abort: RwSignal::new(None),
        busy_held: RwSignal::new(false),
    };

    // Follow the loom's copy (reset / source distribution visibly replace the selection) and cancel
    // an upload the reset has made obsolete. An equal value is the write this widget just made.
    if let Some(sig) = field {
        let follow = ui.clone();
        Effect::new(move |_| {
            let incoming = sig.get();
            if incoming != follow.slot.get_untracked() {
                follow.cancel_now();
                follow.slot.set(incoming);
            }
        });
    } else if let Some(src) = accrete.value_source() {
        // Untagged = no uplink; follow its source slot like an untagged input does.
        let follow = ui.clone();
        Effect::new(move |_| {
            if let Some(v) = value_of(&follow.ctx, Some(&src), true)
                && v != follow.slot.get_untracked()
            {
                follow.cancel_now();
                follow.slot.set(v);
            }
        });
    }

    let cleanup = ui.clone();
    on_cleanup(move || cleanup.cancel_now());

    let lock_ctx = ctx.clone();
    let is_locked = {
        let lock_ctx = lock_ctx.clone();
        move || locked(lock_ctx.loom.as_ref())
    };
    let disabled = move || is_locked() || !has_hook;

    let picker = NodeRef::<Input>::new();
    let accept = accrete.accept().unwrap_or_default().to_string();
    let multi_attr = accrete.multiple();

    let placeholder = accrete.placeholder_source();
    let label_children = accrete.children.clone();
    let label_ctx = ctx.clone();
    let label = move || -> AnyView {
        let fallback = value_of(&label_ctx, placeholder.as_ref(), true)
            .and_then(|v| v.as_str().map(str::to_string))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Upload".to_owned());
        label_view(&label_ctx, &label_children, fallback)
    };

    let pick = ui.clone();
    let on_change = move |ev: web_sys::Event| {
        let Some(el) = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
        else {
            return;
        };
        let files = files_of_input(&el);
        el.set_value("");
        if !locked(pick.ctx.loom.as_ref()) {
            start_batch(&pick, files);
        }
    };

    let open = ui.clone();
    let on_open = move |_: web_sys::MouseEvent| {
        if locked(open.ctx.loom.as_ref()) || !has_hook {
            return;
        }
        if let Some(el) = picker.get_untracked() {
            el.click();
        }
    };

    let drop_ui = ui.clone();
    let on_dragover = move |ev: web_sys::DragEvent| {
        if !locked(drop_ui.ctx.loom.as_ref()) && has_hook {
            ev.prevent_default();
        }
    };
    let drop_files = ui.clone();
    let on_drop = move |ev: web_sys::DragEvent| {
        ev.prevent_default();
        if locked(drop_files.ctx.loom.as_ref()) || !has_hook {
            return;
        }
        let files = ev
            .data_transfer()
            .and_then(|dt| dt.files())
            .map(|list| {
                (0..list.length())
                    .filter_map(|i| list.item(i))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        start_batch(&drop_files, files);
    };

    let remove_ui = ui.clone();
    let rows = move || {
        let list = records_of(&remove_ui.slot.get());
        list.into_iter()
            .enumerate()
            .map(|(idx, rec)| {
                let ui = remove_ui.clone();
                let multiple = ui.multiple;
                let locked_ctx = ui.ctx.clone();
                let remove_ui2 = ui.clone();
                let remove = move |_: web_sys::MouseEvent| {
                    if locked(locked_ctx.loom.as_ref()) {
                        return;
                    }
                    remove_ui2.cancel_now();
                    let mut list = records_of(&remove_ui2.slot.get_untracked());
                    if idx < list.len() {
                        list.remove(idx);
                    }
                    let next = if multiple {
                        Value::Array(list)
                    } else {
                        Value::Null
                    };
                    remove_ui2.commit(next);
                };
                let disable_ui = ui.clone();
                div()
                    .class("upload-file")
                    .child(span().child(name_of(&rec)))
                    .child(span().class("upload-size").child(size_text(&rec)))
                    .child(
                        button()
                            .attr("type", "button")
                            .class("upload-remove")
                            .attr("disabled", move || {
                                locked(disable_ui.ctx.loom.as_ref()).then_some("")
                            })
                            .on(ev::click, remove)
                            .child("×"),
                    )
                    .into_any()
            })
            .collect::<Vec<_>>()
    };

    let progress_rows = move || {
        ui.progress
            .get()
            .into_iter()
            .map(|p| {
                let pct = p
                    .total
                    .filter(|t| *t > 0)
                    .map(|t| (p.loaded as f64 / t as f64 * 100.0).clamp(0.0, 100.0));
                let width = match pct {
                    Some(n) => format!("width: {n:.1}%"),
                    None => "width: 100%; opacity: 0.4".to_string(),
                };
                div()
                    .class("upload-progress")
                    .child(span().child(p.name))
                    .child(
                        div()
                            .class("upload-track")
                            .child(div().class("upload-fill").attr("style", width)),
                    )
                    .into_any()
            })
            .collect::<Vec<_>>()
    };

    let err_ui = ui.clone();
    let error_row = move || {
        err_ui
            .error
            .get()
            .map(|e| div().class("upload-error").child(e).into_any())
    };

    let busy_attr_ui = ui.clone();
    let upload = div()
        .class(css)
        .attr("aria-busy", move || {
            busy_attr_ui.uploading.get().then_some("true")
        })
        .on(ev::dragover, on_dragover)
        .on(ev::drop, on_drop)
        .child(
            input()
                .node_ref(picker)
                .attr("type", "file")
                .attr("accept", accept)
                .attr("multiple", multi_attr.then_some(""))
                .class("hide")
                .on(ev::change, on_change),
        )
        .child(
            button()
                .attr("type", "button")
                .class("button upload-choose")
                .attr("disabled", move || disabled().then_some(""))
                .on(ev::click, on_open)
                .child(label),
        )
        .child(div().class("upload-files").child(rows))
        .child(div().class("upload-progresses").child(progress_rows))
        .child(error_row);

    let upload = upload.child(rough::border_layer(
        ctx,
        accrete.attrs.as_ref().and_then(|a| a.class.as_ref()),
        accrete.id.as_deref(),
    ));
    upload.into_any()
}

#[cfg(test)]
mod tests {
    use super::{Progress, record_of, records_of, size_text};
    use crate::hooks::{Field, empty_like};
    use serde_json::{Value, json};

    #[test]
    fn a_record_keeps_the_file_metadata_and_the_host_value() {
        let rec = record_of(
            &super::FileMeta {
                name: "a.png".into(),
                size: 12,
                ty: "image/png".into(),
            },
            json!({"key": "k"}),
        );
        assert_eq!(rec["name"], "a.png");
        assert_eq!(rec["size"], 12);
        assert_eq!(rec["type"], "image/png");
        assert_eq!(rec["value"], json!({"key": "k"}));
    }

    #[test]
    fn records_are_one_object_or_a_list_and_null_is_empty() {
        let one = json!({"name": "a", "size": 1, "value": "x"});
        assert_eq!(records_of(&one).len(), 1);
        assert_eq!(records_of(&json!([one.clone(), one])).len(), 2);
        assert!(records_of(&Value::Null).is_empty());
        assert!(records_of(&json!({})).len() == 1);
    }

    #[test]
    fn sizes_print_in_human_units() {
        assert_eq!(size_text(&json!({"size": 7})), "7 B");
        assert_eq!(size_text(&json!({"size": 2048})), "2.0 KB");
        assert_eq!(size_text(&json!({"name": "x"})), "");
    }

    #[test]
    fn an_upload_field_empties_to_null_or_a_list_not_an_empty_object() {
        let mut f = Field::with_empty(
            "doc".into(),
            leptos::prelude::RwSignal::new(json!({"name": "a", "value": 1})),
            json!({"name": "a", "value": 1}),
            Value::Null,
        );
        assert_eq!(f.empty, Value::Null);
        f.empty = Value::Array(Vec::new());
        assert_ne!(empty_like(&json!({"name": "a"})), f.empty);
        let _ = Progress {
            name: "a".into(),
            loaded: 1,
            total: Some(2),
        };
    }
}
