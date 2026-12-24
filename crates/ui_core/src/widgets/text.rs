use crate::Ctx;
use crate::class::{common_internal, component_class, external_classes};
use crate::hooks::use_source;
use accrete::{Text, TextAttr};
use leptos::html::*;
use leptos::prelude::*;
use markdown::{Options, to_html_with_options};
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

    let mut internal: Vec<String> = vec!["text".into()];
    if let Some(id) = &accrete.id {
        internal.push(id.clone());
    }
    // `markdown` and `tail` are the component's own classes; they stay before the separator so
    // consumer classes remain the last tokens.
    if markdown {
        internal.push("markdown".into());
    }
    if let Some(tail_class) = tail {
        internal.push(tail_class.into());
    }
    common_internal(&accrete, &mut internal);
    let base_css = component_class("text", &internal.join(" "), &external_classes(&accrete));

    let value = Memo::new(move |_| match use_source(&ctx, &accrete) {
        Some(j) => match j.as_str() {
            Some(s) => s.to_owned(),
            None => j.to_string(),
        },
        None => String::new(),
    });
    let live = RwSignal::new(false);
    let beat = RwSignal::new(false);
    if tail.is_some() {
        let seen = StoredValue::new(value.get_untracked());
        let generation = RwSignal::new(0u32);
        Effect::new(move |_| {
            let now = value.get();
            let previous = seen.get_value();
            let grew = now.len() > previous.len() && now.starts_with(&previous);
            if grew {
                generation.update(|g| *g = g.wrapping_add(1));
                let mine = generation.get_untracked();
                live.set(true);
                // A fresh delta restarts the cycle from its first frame (beat-a/beat-b alternate
                // the animation-name so CSS actually restarts instead of resuming mid-phase).
                beat.update(|b| *b = !*b);
                let _ = leptos::leptos_dom::helpers::set_timeout_with_handle(
                    move || {
                        if generation.get_untracked() == mine {
                            live.set(false);
                        }
                    },
                    Duration::from_millis(TAIL_IDLE_MS),
                );
            } else if now != previous {
                live.set(false);
            }
            seen.set_value(now);
        });
    }

    (move || -> AnyView {
        let text_content = value.get();
        let mut class = base_css.clone();
        if live.get() {
            class.push_str(if beat.get() { " is-live beat-b" } else { " is-live beat-a" });
        }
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
