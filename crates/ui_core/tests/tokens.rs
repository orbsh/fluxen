//! Colours live in the token layer, once (ADR 0055).
//!
//! Two sheets ship: `trait.css` (the traits) and `component.css` (component-only rules, ADR 0093).
//! Outside the palette and the values derived from it they may not write a colour literal — `oklch(0.7 0.12 182.49)` is a literal, while
//! `oklch(from var(--tone) l c h / 0.25)` and `color-mix(in oklab, var(--fg) 12%, transparent)` are
//! derivations and allowed. The colour field's bars are the stated exception: they draw the colour
//! space itself (black to white, the wheel), which is content, not chrome.
//!
//! The module that draws its own chrome (the chart's legend and panels) writes styles from JS and is covered
//! too: it may read `var(--ring)` / `var(--wash)` / `var(--surface)` and may not spell a colour out.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

// The sheet lives in the repo's own `assets/`, which is where everything the renderer serves is sourced from;
// the tests stay in the crate that emits the class names they check.
const TRAIT: &str = include_str!("../../../assets/trait.css");
const COMPONENT: &str = include_str!("../../../assets/component.css");

fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        match rest[start + 2..].find("*/") {
            Some(end) => rest = &rest[start + 2 + end + 2..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

/// The token layer, cut off: what remains is every rule that has to live on tokens.
fn outside_the_tokens(text: &str) -> String {
    let Some(start) = text.find("@layer semantic {") else {
        panic!("the semantic layer is gone — this test has nothing to guard");
    };
    let mut depth = 0usize;
    for (i, ch) in text[start..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return text[start + i + 1..].to_string();
                }
            }
            _ => {}
        }
    }
    panic!("the semantic layer never closes");
}

/// The colour field's bars: `--bar` draws the space itself, so its gradients are allowed to be literals.
fn without_the_bars(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("--bar:") {
        out.push_str(&rest[..start]);
        match rest[start..].find(';') {
            Some(end) => rest = &rest[start + end + 1..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

/// Balanced text after `open`, which is expected to end in `(`.
fn inside_parens(text: &str, open: usize) -> &str {
    let mut depth = 0usize;
    for (i, ch) in text[open..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return &text[open + 1..open + i];
                }
            }
            _ => {}
        }
    }
    &text[open + 1..]
}

fn literals_in(text: &str) -> Vec<String> {
    let text = without_comments(text);
    let mut found = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        let colour_fn = ["oklch", "rgba", "rgb", "hsla", "hsl"]
            .iter()
            .find(|name| rest.starts_with(*name))
            .copied();
        if let Some(name) = colour_fn {
            let open = i + name.len();
            if text[open..].starts_with('(') {
                let inner = inside_parens(&text, open);
                // `from …` takes its colour from another value, and `var(…)` is a token: both are derivations.
                let derived = inner.contains("var(") || inner.contains("from ");
                if !derived {
                    found.push(format!("{name}({})", inner.trim()));
                }
                i = open + 1 + inner.len() + 1;
                continue;
            }
        }
        if let Some(rest) = rest.strip_prefix('#') {
            let run: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect();
            let is_hex =
                matches!(run.len(), 3 | 4 | 6 | 8) && run.chars().all(|c| c.is_ascii_hexdigit());
            if is_hex {
                found.push(format!("#{run}"));
                i += run.len() + 1;
                continue;
            }
        }
        // Advance by a whole character: the sheet is full of prose in comments, and a byte step can land
        // inside a multi-byte character.
        i += rest.chars().next().map_or(1, char::len_utf8);
    }
    found
}

/// One layer's source, braces included. The split of the token face into "what a host may set" and "what the
/// sheet computes" is a real boundary in the cascade — `@layer semantic` is declared first, so a host appends to
/// it and wins — and this test reads the layers rather than a comment heading, so the boundary cannot drift out
/// from under it.
fn layer_block(text: &str, name: &str) -> String {
    let needle = format!("@layer {name} {{");
    let start = text
        .find(&needle)
        .unwrap_or_else(|| panic!("`{needle}` is gone — the split is what this test reads"));
    let mut depth = 0usize;
    for (i, ch) in text[start..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return text[start..start + i + 1].to_string();
                }
            }
            _ => {}
        }
    }
    panic!("`@layer {name}` never closes");
}

/// The two `:root` blocks inside `@layer semantic`: the base values a host may replace, then the
/// semantic values derived from them. One layer, two sections — the boundary is still the cascade.
fn base_and_derived() -> (String, String) {
    let layer = layer_block(TRAIT, "semantic");
    let mut blocks = Vec::new();
    let mut rest = layer.as_str();
    while let Some(pos) = rest.find(":root {") {
        let start = pos + ":root ".len();
        let mut depth = 0usize;
        let mut end = None;
        for (i, ch) in rest[start..].char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(start + i + 1);
                        break;
                    }
                }
                _ => {}
            }
        }
        let end = end.expect("a :root block in the semantic layer never closes");
        blocks.push(rest[start..end].to_string());
        rest = &rest[end..];
    }
    assert_eq!(
        blocks.len(),
        2,
        "the semantic layer carries exactly a base block and a derived block"
    );
    (blocks.remove(0), blocks.remove(0))
}

/// `--name: value;` declarations, with a value that may wrap (the font stack does).
fn declarations(section: &str) -> Vec<(String, String)> {
    let flat = without_comments(section)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    flat.split(';')
        .filter_map(|part| {
            // The first part still carries `@layer options { :root {` in front of the first declaration.
            let part = part.rsplit_once('{').map_or(part, |(_, rest)| rest);
            let (name, value) = part.split_once(':')?;
            let name = name.trim();
            name.starts_with("--")
                .then(|| (name.to_string(), value.trim().to_string()))
        })
        .collect()
}

#[test]
fn a_semantic_base_is_a_leaf_a_host_can_swap() {
    let (base, derived) = base_and_derived();
    let base = declarations(&base);
    let option_names: Vec<&str> = base.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        option_names.len(),
        32,
        "the semantic base states thirty-two settable leaves (fourteen theme colour roles, seven \
         typography tokens including --bg/--fg, seven decoration tokens, four motion tokens: two \
         shared defaults and two frame mount fade tokens); it has {}: {:?}",
        option_names.len(),
        option_names
    );
    for (name, value) in &base {
        let computations: &[&str] = if name == "--bg" || name == "--fg" {
            &["var(", "color-mix(", "from "]
        } else {
            &["var(", "color-mix(", "light-dark(", "from "]
        };
        for computation in computations {
            assert!(
                !value.contains(computation),
                "`{name}` is in the semantic base but computes (`{value}`): a value a host can replace \
                 whole has to stand on its own, or replacing it drops whatever it was derived from"
            );
        }
    }
    let derived_names: Vec<String> = declarations(&derived).into_iter().map(|(n, _)| n).collect();
    for (name, _) in &base {
        assert!(
            !derived_names.contains(name),
            "`{name}` is declared in both sections — a host's value would be overwritten by the sheet"
        );
    }
    assert_eq!(
        derived_names.len(),
        18,
        "the derived section keeps nine colour/shadow/motion tokens, two whitespace steps, the \
         five-step type scale and two motion steps: {:?}",
        derived_names
    );
}

#[test]
fn the_framework_sheet_paints_only_tokens() {
    let found = literals_in(&without_the_bars(&outside_the_tokens(TRAIT)));
    assert!(
        found.is_empty(),
        "colour literals outside `@layer semantic` in trait.css: {found:?}\n\
         Put the value in the token layer (palette, or a derivation of it) and read the token here.\n\
         The colour field's `--bar` gradients are the one stated exception (they draw the colour space)."
    );
    // The component sheet reads the same token layer (ADR 0093) and follows the same rule.
    let found = literals_in(&without_the_bars(COMPONENT));
    assert!(
        found.is_empty(),
        "colour literals in component.css: {found:?}\n\
         Put the value in the token layer and read the token here."
    );
}

#[test]
fn the_chart_module_paints_only_tokens() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/modules/g2chart/index.js"
    );
    let Ok(source) = std::fs::read_to_string(path) else {
        panic!("the chart module is not where this test looks for it: {path}");
    };
    // Line comments are prose here (and hold measured colour values from the ADRs); the block stripper in
    // `literals_in` only knows `/* … */`.
    let source: String = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    // `oklchCss(…)` and the helpers build colours from numbers the reader chose — that is not chrome, it is the
    // value. Only the styles the module *writes* are guarded, and those are the ones with a colour function in
    // them; the builder's own uses are calls, not CSS text.
    let mut found: Vec<String> = literals_in(&source)
        .into_iter()
        .filter(|literal| {
            literal.starts_with("rgba") || literal.starts_with("rgb(") || literal.starts_with('#')
        })
        .collect();
    found.sort();
    found.dedup();
    assert!(
        found.is_empty(),
        "colour literals in the chart module: {found:?}\n\
         A module is not an exception: read var(--ring), var(--wash), var(--surface)."
    );
}
