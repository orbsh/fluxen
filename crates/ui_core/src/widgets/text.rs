use crate::Ctx;
use crate::class::{common_traits, component_class, external_classes};
use crate::hooks::use_source;
use crate::widgets::markdown::{MarkdownDelta, MarkdownDoc};
use accrete::{Text, TextAttr, TextTailPreset};
use leptos::html::*;
use leptos::prelude::*;
use leptos::tachys::reactive_graph::OwnedView;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Idle time after the last text growth before the streaming tail fades out.
const TAIL_IDLE_MS: u64 = 1000;

/// One text node's markdown stream, rendered as keyed top-level blocks. Committed blocks keep
/// their DOM nodes and HTML; only the active tail block changes as tokens arrive (ADR 0103).
struct MarkdownView {
    runtime: Rc<RefCell<MarkdownDoc>>,
    keys: RwSignal<Vec<u64>>,
    signals: Arc<Mutex<HashMap<u64, RwSignal<Arc<str>>>>>,
    owner: Owner,
    tail: Option<Arc<str>>,
}

impl MarkdownView {
    fn new(tail: Option<Arc<str>>) -> Self {
        let owner = match Owner::current() {
            Some(owner) => owner,
            None => Owner::new(),
        };
        let keys = RwSignal::new(Vec::new());
        let runtime = Rc::new(RefCell::new(MarkdownDoc::new()));
        let signals = Arc::new(Mutex::new(HashMap::new()));
        Self {
            runtime,
            keys,
            signals,
            owner,
            tail,
        }
    }

    fn apply(&self, delta: MarkdownDelta) {
        let live: HashSet<u64> = delta.keys.iter().copied().collect();
        let mut signals = self
            .signals
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        signals.retain(|id, _| live.contains(id));
        for (id, html) in delta.updates {
            if let Some(signal) = signals.get(&id).copied() {
                signal.set(html);
            } else {
                let owner = self.owner.clone();
                let signal = owner.with(|| RwSignal::new(html));
                signals.insert(id, signal);
            }
        }
        drop(signals);
        let unchanged = self.keys.with_untracked(|current| *current == delta.keys);
        if !unchanged {
            self.keys.set(delta.keys);
        }
    }

    fn sync(&self, text: &str) {
        let delta = self.runtime.borrow_mut().sync(text);
        self.apply(delta);
    }

    fn body(&self) -> AnyView {
        let keys = self.keys;
        let signals = Arc::clone(&self.signals);
        let owner = self.owner.clone();
        let tail = self.tail.clone();
        (move || -> AnyView {
            let ks = keys.get();
            let signals = Arc::clone(&signals);
            let owner = owner.clone();
            let tail = tail.clone();
            leptos::tachys::view::keyed::keyed(
                ks,
                |id: &u64| *id,
                move |_index: usize, id: u64| {
                    let item_owner = owner.with(Owner::new);
                    let signal = signals
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .get(&id)
                        .copied();
                    let tail = tail.clone();
                    let view = item_owner.with(|| {
                        (move || -> AnyView {
                            let html = signal
                                .map(|signal| signal.get())
                                .unwrap_or_else(|| Arc::from(""));
                            let html = if keys.with(|ks| ks.last() == Some(&id)) {
                                tail.as_deref()
                                    .map(|tail| inject_tail(&html, tail))
                                    .unwrap_or_else(|| html.to_string())
                            } else {
                                html.to_string()
                            };
                            div().class("text-block").inner_html(html).into_any()
                        })
                        .into_any()
                    });
                    (
                        move |_index: usize| {},
                        OwnedView::new_with_owner(view, item_owner),
                    )
                },
            )
            .into_any()
        })
        .into_any()
    }
}

/// The six typing-cursor presets' inner markup (icons2). The outer `.text-tail` wrapper is added
/// by the caller; motion and layout live in `component.css` under `.text-tail`.
fn tail_inner(preset: TextTailPreset) -> &'static str {
    match preset {
        TextTailPreset::dot => r#"<span class="tail-dot"></span>"#,
        TextTailPreset::bar => r#"<span class="tail-bar"></span>"#,
        TextTailPreset::sparkle => r#"<svg class="tail-sparkle" viewBox="0 0 24 24" fill="currentColor"><path d="M12 2l2.4 7.2L22 12l-7.6 2.8L12 22l-2.4-7.2L2 12l7.6-2.8L12 2z"/></svg>"#,
        TextTailPreset::ring => r#"<svg class="tail-ring" viewBox="0 0 24 24" fill="none"><circle cx="12" cy="12" r="5" fill="currentColor"/><circle class="tail-ring-outer" cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2.5"/></svg>"#,
        TextTailPreset::block => r#"<span class="tail-block"></span>"#,
        TextTailPreset::dots => r#"<span class="tail-dots"><i></i><i></i><i></i></span>"#,
    }
}

fn inject_tail(html: &str, tail: &str) -> String {
    match html.rfind("</") {
        Some(index) => format!("{}{}{}", &html[..index], tail, &html[index..]),
        None => format!("{html}{tail}"),
    }
}

/// Text: takes `source` (slot value or literal); renders GitHub-flavoured markdown by default,
/// and plain text only when `attrs.format` is `plain`. `TextAttr.tail` adds a typing-cursor
/// preset that follows the last character while the text changes: every change toggles
/// `beat-a`/`beat-b` (two identical keyframe names) so the animation restarts its normal cycle
/// from the first frame; 1 s of quiet stops it. The six presets are `dot`, `bar`, `sparkle`,
/// `ring`, `block`, `dots` (ADR 0109).
pub fn text_(accrete: Text, ctx: &Ctx) -> AnyView {
    let ctx = ctx.clone();
    let plain = matches!(
        &accrete.attrs,
        Some(TextAttr {
            format: Some(fmt),
            ..
        }) if fmt == "plain"
    );
    let markdown = !plain;
    let tail = accrete.attrs.as_ref().and_then(|a| a.tail);
    let tail_class = tail.map(|preset| format!("tail-{}", preset.as_str()));
    let tail_html = tail.map(|preset| format!("<span class=\"text-tail\">{}</span>", tail_inner(preset)));
    let tail_inner_owned = tail.map(|preset| tail_inner(preset).to_string());
    let live_only = accrete.attrs.as_ref().is_some_and(|a| a.live);
    let tracks_stream = tail.is_some() || live_only;

    let mut own_base: Vec<String> = vec!["text".into()];
    if let Some(id) = &accrete.id {
        own_base.push(id.clone());
    }
    // `markdown` and the tail kind are the component's own words (ADR 0093): state left of `_`,
    // the shared traits right of it, consumer classes after `__`.
    if markdown {
        own_base.push("markdown".into());
    }
    if let Some(tail_class) = tail_class {
        own_base.push(tail_class);
    }
    let mut traits: Vec<String> = Vec::new();
    common_traits(&accrete, &mut traits);
    let traits_str = traits.join(" ");
    let external = external_classes(&accrete);

    let value = Memo::new(move |_| match use_source(&ctx, &accrete) {
        Some(j) => match j.as_str() {
            Some(s) => s.to_owned(),
            None => j.to_string(),
        },
        None => String::new(),
    });
    let live = RwSignal::new(false);
    let beat = RwSignal::new(false);
    let tail_timer: Arc<Mutex<Option<leptos::leptos_dom::helpers::TimeoutHandle>>> =
        Arc::new(Mutex::new(None));
    if tracks_stream {
        let timer_cleanup = Arc::clone(&tail_timer);
        on_cleanup(move || {
            if let Ok(mut open) = timer_cleanup.lock()
                && let Some(handle) = open.take() {
                    handle.clear();
                }
        });
        let seen = StoredValue::new(value.get_untracked());
        let generation = Arc::new(AtomicU32::new(0));
        Effect::new(move |_| {
            let now = value.get();
            let previous = seen.get_value();
            if now != previous {
                let mine = generation.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
                live.set(true);
                // A fresh delta restarts the cycle from its first frame (beat-a/beat-b alternate
                // the animation-name so CSS actually restarts instead of resuming mid-phase).
                beat.update(|b| *b = !*b);
                if let Ok(mut open) = tail_timer.lock()
                    && let Some(handle) = open.take() {
                        handle.clear();
                    }
                let timer_slot = Arc::clone(&tail_timer);
                let gen_check = Arc::clone(&generation);
                match leptos::leptos_dom::helpers::set_timeout_with_handle(
                    move || {
                        if let Ok(mut open) = timer_slot.lock() {
                            open.take();
                        }
                        if gen_check.load(Ordering::SeqCst) == mine {
                            live.set(false);
                        }
                    },
                    Duration::from_millis(TAIL_IDLE_MS),
                ) {
                    Ok(handle) => {
                        if let Ok(mut open) = tail_timer.lock() {
                            *open = Some(handle);
                        }
                    }
                    Err(e) => tracing::warn!("text: could not start the tail timer: {e:?}"),
                }
            }
            seen.set_value(now);
        });
    }

    let own_base = own_base.join(" ");
    let class = move || {
        // The streaming state is the component's own word and lives left of `_` (ADR 0093).
        let mut own = own_base.clone();
        if live.get() {
            own.push_str(if beat.get() {
                " live beat-b"
            } else {
                " live beat-a"
            });
        }
        component_class("text", &own, &traits_str, &external)
    };

    if markdown {
        let blocks = MarkdownView::new(tail_html.map(Arc::from));
        blocks.sync(&value.get_untracked());
        let reactive_blocks = Rc::new(blocks);
        let effect_blocks = Rc::clone(&reactive_blocks);
        Effect::new(move |_| {
            effect_blocks.sync(&value.get());
        });
        let body = reactive_blocks.body();
        div().class(class).child(body).into_any()
    } else if let Some(inner) = tail_inner_owned {
        div()
            .class(class)
            .child(move || value.get())
            .child(span().class("text-tail").inner_html(inner))
            .into_any()
    } else {
        div().class(class).child(move || value.get()).into_any()
    }
}
