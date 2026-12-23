use crate::Ctx;
use crate::hooks::{use_common_css, use_source};
use accrete::{Text, TextAttr};
use leptos::html::*;
use leptos::prelude::*;
use markdown::{Options, to_html_with_options};
use std::time::Duration;

/// Idle time after the last text growth before the streaming tail fades out.
const TAIL_IDLE_MS: u64 = 1000;

/// Text: takes `source` (slot value or literal); renders GitHub-flavoured markdown by default,
/// and plain text only when `attrs.format` is `plain`. `TextAttr.tail` adds a streaming indicator
/// that follows the last character while the text grows: the glyph's animation runs continuously
/// and 1 s of quiet only fades its visibility, so a delta arriving inside the window continues the
/// same blink rhythm instead of restarting it.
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

    let mut css = vec!["text"];
    if let Some(id) = &accrete.id {
        css.push(id);
    }
    use_common_css(&mut css, &accrete);
    // markdown goes into the same join: two .class() calls on one element land on the same class attribute,
    // and the latter squeezes the former out entirely (measured: a markdown node's class list kept only "markdown", text/user classes/id all lost).
    // `markdown` is the default; `plain` keeps the class off so the plain selector and p-free text apply.
    if markdown {
        css.push("markdown");
    }
    if let Some(tail_class) = tail {
        css.push(tail_class);
    }
    let base_css = css.join(" ");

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
