//! What a page says about its own boot (ADR 0045). Transport facts live in the host's JS
//! session layer; the renderer only learns its codec and option slot.

use content::codec::CodecType;

/// The arguments of `mount(el, opts)`. A transport hook is NOT here: a live JS object is not data,
/// so the caller takes it off the same object and hands it to `hook::wrap` before calling in.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Opts {
    pub codec: Option<String>,
    /// The slot this page's options live in (ADR 0038 §2 revised); an empty string means "no slot at all".
    pub config: Option<String>,
    /// Preloaded template definitions (host.js resolves `templates` URLs before calling wasm).
    /// Registered before any frame is consumed; node templates validate here so a bad file is
    /// a mount error, not a half-mounted page.
    #[serde(default)]
    pub templates: Vec<content::InfluxTmpl>,
}

/// What the boot will actually do.
#[derive(Debug, Clone)]
pub struct Boot {
    pub codec: CodecType,
    /// `None` means "no option slot on this page".
    pub config: Option<String>,
    /// Definitions loaded from `templates` URLs (or supplied directly by a raw `mount`).
    pub templates: Vec<content::InfluxTmpl>,
}

impl Boot {
    /// `Err` is a mount error: a value is present and unusable, which is never downgraded to a default.
    pub fn resolve(opts: Option<&Opts>) -> Result<Self, String> {
        let empty = Opts::default();
        let o = opts.unwrap_or(&empty);

        let codec = match o.codec.as_deref() {
            None => CodecType::Acc,
            Some(c) => c
                .trim()
                .parse::<CodecType>()
                .map_err(|_| format!("fluxen: codec {c:?} is neither json nor acc"))?,
        };

        // An absent `config` keeps the default slot; an empty one says the page has no options at all.
        let config = match o.config.as_deref() {
            None => Some(ui_core::ctx::DEFAULT_CONFIG_SLOT.to_owned()),
            Some(name) if name.trim().is_empty() => None,
            Some(name) => Some(name.trim().to_owned()),
        };

        let templates = o.templates.clone();
        for def in &templates {
            ui_core::ctx::validate_template(def)?;
        }

        Ok(Self {
            codec,
            config,
            templates,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(json: &str) -> Opts {
        serde_json::from_str(json).expect("opts")
    }

    #[test]
    fn nothing_said_is_the_defaults() {
        let b = Boot::resolve(None).expect("resolve");
        assert_eq!(b.codec, CodecType::Acc);
        assert_eq!(b.config.as_deref(), Some(ui_core::ctx::DEFAULT_CONFIG_SLOT));
    }

    #[test]
    fn a_value_that_cannot_be_used_is_an_error_not_a_default() {
        assert!(Boot::resolve(Some(&opts(r#"{"codec": "protobuf"}"#))).is_err());
        // Transport facts belong to host.js, so the renderer refuses them as unknown keys.
        assert!(serde_json::from_str::<Opts>(r#"{"host": "box.d"}"#).is_err());
        assert!(serde_json::from_str::<Opts>(r#"{"path": "/channel"}"#).is_err());
        assert!(serde_json::from_str::<Opts>(r#"{"query": {}}"#).is_err());
        assert!(serde_json::from_str::<Opts>(r#"{"policy": {"retry": false}}"#).is_err());
    }

    #[test]
    fn an_empty_slot_option_means_no_slot_at_all() {
        let b = Boot::resolve(Some(&opts(r#"{"config": ""}"#))).expect("resolve");
        assert_eq!(b.config, None);
    }

    #[test]
    fn an_unknown_option_key_is_refused() {
        assert!(serde_json::from_str::<Opts>(r#"{"hearbeats": 5000}"#).is_err());
    }

    #[test]
    fn templates_are_data_and_a_bad_node_tree_is_a_mount_error() {
        let good = r#"{"templates":[{"name":"row","data":{"type":"text","slot":{"value":{"default":"ok"}}}}]}"#;
        let b = Boot::resolve(Some(&opts(good))).expect("good node template");
        assert_eq!(b.templates.len(), 1);
        assert_eq!(b.templates[0].name, "row");

        // An op template is stored as given and is not validated at mount.
        let op = r#"{"templates":[{"name":"say","params":["text"],"data":{"action":"set","slot":"x","data":{"type":"text","slot":{"value":{"default":"$text"}}}}}]}"#;
        assert!(Boot::resolve(Some(&opts(op))).is_ok());

        let bad = r#"{"templates":[{"name":"bad","data":{"type":"not-a-node"}}]}"#;
        let err = Boot::resolve(Some(&opts(bad))).expect_err("bad node template");
        assert!(err.contains("bad"), "{err}");
        assert!(serde_json::from_str::<Opts>(r#"{"templates":"/templates.json"}"#).is_err());
    }
}
