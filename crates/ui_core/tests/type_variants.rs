//! The semantic type variants: the names a venue's token table maps onto (`variant=` on the wire).
//!
//! A variant is ONE class, and it has to draw what its name says. `heading-*` changes the page's
//! layout, so it is a modifier beside `.text` (like `.bold`) rather than an `is-` state — the
//! grammar in `trait.css` says `is-*` never changes layout. `muted` and `danger` are the tone
//! dimension's intents, kept here so a producer names what it means and the sheet picks the role.
//!
//! This test holds the names to what they draw, the way `utilities.rs` holds the layout knobs:
//! without it a renamed class is a page that silently loses its emphasis.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

const TRAIT: &str = include_str!("../../../assets/trait.css");
const COMPONENT: &str = include_str!("../../../assets/component.css");

/// The body of the rule whose selector is `selector`, by brace counting: the CSS is read as text,
/// so the nesting has to be followed rather than assumed.
fn block(css: &str, selector: &str) -> String {
    let at = css
        .find(selector)
        .unwrap_or_else(|| panic!("{selector} is not in the sheet"));
    let open = css[at..].find('{').expect("a rule opens") + at;
    let mut depth = 0usize;
    for (i, ch) in css[open..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return css[open + 1..open + i].to_string();
                }
            }
            _ => {}
        }
    }
    panic!("{selector} is never closed");
}

/// The declarations of one nested rule (`&.name { … }`) inside `text`.
fn variant(text: &str, name: &str) -> String {
    block(text, &format!("&.{name} {{"))
}

#[test]
fn every_variant_draws_what_its_name_says() {
    let text = block(COMPONENT, ":where(.text) {");
    let h1 = variant(&text, "heading-1");
    assert!(
        h1.contains("font-size: var(--size-xl)"),
        "heading-1 is the xl step: {h1}"
    );
    assert!(
        h1.contains("font-weight: 600"),
        "a heading is not body weight: {h1}"
    );
    let h2 = variant(&text, "heading-2");
    assert!(
        h2.contains("font-size: var(--size-lg)"),
        "heading-2 is the lg step: {h2}"
    );
    let h3 = variant(&text, "heading-3");
    assert!(
        h3.contains("font-size: var(--font-size)"),
        "heading-3 is the base step: {h3}"
    );
    let muted = variant(&text, "muted");
    assert!(
        muted.contains("color: var(--muted-fg)"),
        "muted is the muted foreground role: {muted}"
    );
    let danger = variant(&text, "danger");
    assert!(
        danger.contains("color: var(--error)"),
        "danger is the error role: {danger}"
    );
    let truncate = variant(&text, "truncate");
    assert!(
        truncate.contains("text-overflow: ellipsis")
            && truncate.contains("white-space: nowrap")
            && truncate.contains(".text-block > *"),
        "truncate must reach the markdown line box, not only the outer text box: {truncate}"
    );
}

#[test]
fn the_reading_rhythm_comes_from_the_line_height_token() {
    let text = block(COMPONENT, ":where(.text) {");
    assert!(
        text.contains("line-height: var(--line-height)"),
        "body text reads --line-height: {text}"
    );
    for (name, delta) in [
        ("heading-1", "0.3"),
        ("heading-2", "0.25"),
        ("heading-3", "0.2"),
    ] {
        let v = variant(&text, name);
        assert!(
            v.contains(&format!("line-height: calc(var(--line-height) - {delta})")),
            "{name} derives its tighter leading from --line-height: {v}"
        );
    }
}

#[test]
fn a_variant_writes_no_colour_of_its_own() {
    // A variant names an intent; the colour is the token layer's. A literal here would be a second
    // truth about the palette that `tests/tokens.rs` cannot see inside a nested block.
    let text = block(COMPONENT, ":where(.text) {");
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("color:") {
            assert!(
                rest.trim_start().starts_with("var(--"),
                "a variant's colour is a token, not a literal: {line}"
            );
        }
    }
}

#[test]
fn the_type_scale_is_named_once() {
    // The `text-*` utilities and the headings read the same variables, so the two cannot drift.
    let tokens = block(TRAIT, "@layer semantic {");
    for (name, value) in [
        ("--size-sm", "0.6rem"),
        ("--size-md", "0.8rem"),
        ("--size-lg", "1.6rem"),
        ("--size-xl", "2rem"),
        ("--size-xxl", "4rem"),
    ] {
        assert!(
            tokens.contains(&format!("{name}: {value};")),
            "{name} is the scale's own step ({value})"
        );
    }
    for (class, token) in [
        ("text-sm", "--size-sm"),
        ("text-md", "--size-md"),
        ("text-lg", "--size-lg"),
        ("text-xl", "--size-xl"),
        ("text-xxl", "--size-xxl"),
    ] {
        // The utilities are top-level classes; only the variants are nested beside `.text`.
        let rule = block(TRAIT, &format!(".{class} {{"));
        assert!(
            rule.contains(&format!("font-size: var({token})")),
            ".{class} reads {token}: {rule}"
        );
    }
}
