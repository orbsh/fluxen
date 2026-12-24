use crate::Ctx;
use crate::class::{common_traits, component_class, external_classes};
use crate::hooks::use_source;
use accrete::{Text, TextAttr};
use leptos::html::*;
use leptos::prelude::*;
use markdown::{Options, to_html_with_options};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Idle time after the last text growth before the streaming tail fades out.
const TAIL_IDLE_MS: u64 = 1000;

/// Text: takes `source` (slot value or literal); renders GitHub-flavoured markdown by default,
/// and plain text only when `attrs.format` is `plain`. `TextAttr.tail` adds a streaming indicator
/// that follows the last character while the text grows: every delta toggles `beat-a`/`beat-b`
/// (two identical keyframe names) so the animation restarts its normal cycle from the first
/// frame; 1 s of quiet fades it out.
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
    let tail = accrete
        .attrs
        .as_ref()
        .and_then(|a| a.tail.as_deref())
        .filter(|name| !name.is_empty())
        .map(|name| match name {
            "gear" => "tail-gear",
            "runner" => "tail-runner",
            _ => "tail-block",
        });

    let mut own_base: Vec<String> = vec!["text".into()];
    if let Some(id) = &accrete.id {
        own_base.push(id.clone());
    }
    // `markdown` and the tail kind are the component's own words (ADR 0093): state left of `_`,
    // the shared traits right of it, consumer classes after `__`.
    if markdown {
        own_base.push("markdown".into());
    }
    if let Some(tail_class) = tail {
        own_base.push(tail_class.into());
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
    if tail.is_some() {
        let timer_cleanup = Arc::clone(&tail_timer);
        on_cleanup(move || {
            if let Ok(mut open) = timer_cleanup.lock() {
                if let Some(handle) = open.take() {
                    handle.clear();
                }
            }
        });
        let seen = StoredValue::new(value.get_untracked());
        let generation = Arc::new(AtomicU32::new(0));
        Effect::new(move |_| {
            let now = value.get();
            let previous = seen.get_value();
            let grew = now.len() > previous.len() && now.starts_with(&previous);
            if grew {
                let mine = generation.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
                live.set(true);
                // A fresh delta restarts the cycle from its first frame (beat-a/beat-b alternate
                // the animation-name so CSS actually restarts instead of resuming mid-phase).
                beat.update(|b| *b = !*b);
                if let Ok(mut open) = tail_timer.lock() {
                    if let Some(handle) = open.take() {
                        handle.clear();
                    }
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
            } else if now != previous {
                live.set(false);
            }
            seen.set_value(now);
        });
    }

    let own_base = own_base.join(" ");
    (move || -> AnyView {
        let text_content = value.get();
        // The streaming state is the component's own word and lives left of `_` (ADR 0093).
        let mut own = own_base.clone();
        if live.get() {
            own.push_str(if beat.get() { " live beat-b" } else { " live beat-a" });
        }
        let class = component_class("text", &own, &traits_str, &external);
        if markdown
            && let Ok(md_html) = to_html_with_options(&text_content, &Options::gfm())
        {
            div().class(class).inner_html(md_html).into_any()
        } else {
            div().class(class).child(text_content).into_any()
        }
    })
    .into_any()
}
