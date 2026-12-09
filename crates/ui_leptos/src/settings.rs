//! What a page says about its own boot (ADR 0045), and the one thing it no longer says: the address (ADR 0046).
//!
//! One door: the arguments of `mount(el, opts)`. The address is the host's fact — it reads its own URL or its own
//! storage and hands the extra socket parameters in as `query`; the boot joins and escapes them without
//! interpreting the keys. Attributes are gone for the same reason: a setting that could be said twice needs a
//! rule for which one wins, and no page ever asked that question.
//!
//! The resolution is plain data so it has tests that need no browser; the DOM is read by the caller.

use content::codec::CodecType;
use transport::reconnect::{Policy, TransportConfig};

/// The arguments of `mount(el, opts)`. A transport hook is NOT here: a live JS object is not data, so the
/// caller takes it off the same object and hands it to `hook::wrap` before calling in.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Opts {
    pub host: Option<String>,
    pub path: Option<String>,
    pub codec: Option<String>,
    /// Extra parameters for the socket's address. The host decides what they mean; the boot only
    /// joins and escapes them, because the address is the host's fact and not ours (ADR-0046).
    pub query: Option<std::collections::BTreeMap<String, String>>,
    /// The slot this page's options live in (ADR 0038 §2 revised); an empty string means "no slot at all".
    pub config: Option<String>,
    /// The socket's policy — the shape ADR 0044 §2 defines, so one vocabulary for one decision.
    pub policy: Option<TransportConfig>,
}

/// What the boot will actually do.
#[derive(Debug, Clone)]
pub struct Boot {
    /// `None` means "the document's own host" — resolved by the caller, which has a `Location`.
    pub host: Option<String>,
    pub path: String,
    pub codec: CodecType,
    /// The host's extra address parameters, already de-duplicated, in their given order.
    pub query: Vec<(String, String)>,
    /// `None` means "no option slot on this page".
    pub config: Option<String>,
    pub policy: Policy,
    /// Whether the page named a policy — a page that also installed a hook is told when it did.
    pub policy_said: bool,
}

impl Boot {
    /// `Err` is a mount error: a value is present and unusable, which is never downgraded to a default.
    pub fn resolve(opts: Option<&Opts>) -> Result<Self, String> {
        let empty = Opts::default();
        let o = opts.unwrap_or(&empty);

        let codec = match o.codec.as_deref() {
            None => CodecType::Cbor,
            Some(c) => c
                .trim()
                .parse::<CodecType>()
                .map_err(|_| format!("fluxen: codec {c:?} is neither json nor cbor"))?,
        };

        let path = match o.path.as_deref() {
            None => "/channel".to_owned(),
            Some(p) if p.starts_with('/') => p.to_owned(),
            Some(p) => return Err(format!("fluxen: path {p:?} must start with '/'")),
        };

        // An absent `config` keeps the default slot; an empty one says the page has no options at all.
        let config = match o.config.as_deref() {
            None => Some(ui_core::ctx::DEFAULT_CONFIG_SLOT.to_owned()),
            Some(name) if name.trim().is_empty() => None,
            Some(name) => Some(name.trim().to_owned()),
        };

        let policy = match o.policy.as_ref() {
            None => Policy::default(),
            Some(cfg) => cfg
                .policy()
                .map_err(|e| format!("fluxen: opts.policy: {e}"))?,
        };

        let host = match o.host.as_deref() {
            None => None,
            Some(h) => Some(checked_host(h)?),
        };

        Ok(Self {
            host,
            path,
            codec,
            query: o.query.clone().unwrap_or_default().into_iter().collect(),
            config,
            policy,
            policy_said: o.policy.is_some(),
        })
    }
}

/// A host option is the address's `host[:port]` — the boot joins it after `ws://` (ADR 0046). An empty value,
/// surrounding whitespace, or a scheme would build an unusable URL, and `mount` would then reconnect forever
/// instead of saying so once.
fn checked_host(host: &str) -> Result<String, String> {
    if host.trim().is_empty() {
        return Err("fluxen: host is empty — drop it, or give a bare host[:port]".to_owned());
    }
    if host.trim() != host {
        return Err(format!("fluxen: host {host:?} has surrounding whitespace"));
    }
    if host.contains("://") {
        return Err(format!(
            "fluxen: host {host:?} carries a scheme — give a bare host[:port]"
        ));
    }
    Ok(host.to_owned())
}

/// Join the socket address (ADR 0046): the scheme follows the page protocol, the parts are the
/// host's and arrive already escaped. Pure assembly — no DOM — so the scheme rule is testable on
/// the host. An https page must get `wss`, or the browser blocks the mixed-content socket.
pub fn ws_url(
    host: &str,
    path: &str,
    codec: &str,
    query: &[(String, String)],
    secure: bool,
) -> String {
    let scheme = if secure { "wss" } else { "ws" };
    let mut url = format!("{}://{}{}?codec={}", scheme, host, path, codec);
    for (key, value) in query {
        url.push_str(&format!("&{}={}", key, value));
    }
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scheme_follows_the_page_protocol() {
        let q: Vec<(String, String)> = vec![];
        assert_eq!(
            ws_url("h", "/channel", "cbor", &q, true),
            "wss://h/channel?codec=cbor",
            "an https page gets wss, not a blocked ws://"
        );
        assert_eq!(
            ws_url("h", "/channel", "cbor", &q, false),
            "ws://h/channel?codec=cbor"
        );
    }

    #[test]
    fn query_pairs_are_joined_in_order_already_escaped() {
        let q = vec![
            ("token".to_owned(), "abc".to_owned()),
            ("ui%3Ax".to_owned(), "1".to_owned()),
        ];
        assert_eq!(
            ws_url("h", "/channel", "json", &q, false),
            "ws://h/channel?codec=json&token=abc&ui%3Ax=1"
        );
    }

    fn opts(json: &str) -> Opts {
        serde_json::from_str(json).expect("opts")
    }

    #[test]
    fn nothing_said_is_the_defaults() {
        let b = Boot::resolve(None).expect("resolve");
        assert_eq!(b.host, None);
        assert_eq!(b.path, "/channel");
        assert_eq!(b.codec, CodecType::Cbor);
        assert!(b.query.is_empty());
        assert_eq!(b.config.as_deref(), Some(ui_core::ctx::DEFAULT_CONFIG_SLOT));
        assert_eq!(b.policy, Policy::default());
        assert!(!b.policy_said);
    }

    #[test]
    fn the_address_parameters_are_the_hosts_and_we_only_join_them() {
        // ADR 0046: the boot has no field for a token and no branch for one — it is one more query pair.
        let b = Boot::resolve(Some(&opts(r#"{"query": {"ui:x": "1", "token": "abc"}}"#)))
            .expect("resolve");
        assert_eq!(
            b.query,
            vec![
                ("token".to_owned(), "abc".to_owned()),
                ("ui:x".to_owned(), "1".to_owned())
            ],
            "in key order; escaping happens where the URL is built"
        );
    }

    #[test]
    fn a_token_is_not_an_option_of_its_own() {
        assert!(serde_json::from_str::<Opts>(r#"{"token": "abc"}"#).is_err());
    }

    #[test]
    fn a_value_that_cannot_be_used_is_an_error_not_a_default() {
        assert!(Boot::resolve(Some(&opts(r#"{"codec": "protobuf"}"#))).is_err());
        assert!(Boot::resolve(Some(&opts(r#"{"path": "channel"}"#))).is_err());
        // `dead: 0` is the spelled-out "no window", not an error...
        let none = Boot::resolve(Some(&opts(r#"{"policy": {"dead": 0}}"#))).expect("resolve");
        assert_eq!(none.policy.dead, None);
        // ...and a knob that no longer exists is refused before that, by the options' own shape: the probe was
        // removed (ADR 0044, revised), and a page still asking for it is told rather than quietly ignored.
        assert!(serde_json::from_str::<Opts>(r#"{"policy": {"heartbeat": 5000}}"#).is_err());
        assert!(serde_json::from_str::<Opts>(r#"{"policy": {"hearbeats": 1}}"#).is_err());
    }

    #[test]
    fn a_policy_in_the_call_is_said_and_parsed() {
        let o = opts(r#"{"policy": {"dead": 9000, "retry": false}}"#);
        let b = Boot::resolve(Some(&o)).expect("resolve");
        assert!(b.policy_said);
        assert_eq!(
            b.policy.dead,
            Some(transport::reconnect::DeadWindow { dead_ms: 9_000 })
        );
        assert_eq!(b.policy.backoff, None);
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
}

#[cfg(test)]
mod host_tests {
    use super::{Boot, Opts};

    fn opts(json: &str) -> Opts {
        serde_json::from_str(json).expect("opts")
    }

    #[test]
    fn an_unusable_host_is_a_mount_error_not_a_default() {
        for bad in ["", "   ", "https://x", " x"] {
            let json = serde_json::json!({ "host": bad });
            let o = opts(&json.to_string());
            assert!(
                Boot::resolve(Some(&o)).is_err(),
                "a host of {bad:?} must be rejected, not mounted"
            );
        }
    }

    #[test]
    fn a_bare_host_and_port_is_taken_as_is() {
        let b = Boot::resolve(Some(&opts(r#"{"host": "box.d:7760"}"#))).expect("resolve");
        assert_eq!(b.host.as_deref(), Some("box.d:7760"));
    }
}
