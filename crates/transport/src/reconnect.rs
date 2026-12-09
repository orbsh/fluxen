//! When a socket is dead, and how long to wait before trying again (ADR 0044).
//!
//! This module is pure arithmetic on purpose: the decision has to be testable without a browser, and the
//! wasm transport only ever asks it "how long do I sleep now".

use serde::Deserialize;

/// How long inbound silence may last before the transport stops believing in the socket (ADR 0044, revised).
///
/// Silence is evidence only where the conversation is expected to keep talking. A page whose producer pushes on
/// change is silent whenever nothing changed, so a dead window cannot be a default — it is a number the page
/// states about its own traffic. Nothing is ever sent to ask the question: "are you there" in the page's
/// vocabulary would be the framework inventing an event, and `__ping__`/`__pong__` were exactly that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeadWindow {
    /// Inbound silence longer than this means the link is gone: close it and let the supervisor reconnect.
    pub dead_ms: u64,
}

impl DeadWindow {
    /// Zero is "off" and is spelled by leaving the key out; a window of no time is a number with no meaning.
    pub fn checked(self) -> Result<Self, String> {
        if self.dead_ms == 0 {
            return Err(
                "dead window: dead_ms must be > 0 (0 means off — leave the key out)".into(),
            );
        }
        Ok(self)
    }
}

/// The page's transport knobs, as `mount(el, opts).policy` carries them (ADR 0045 §2).
///
/// ```text
/// {"dead": 10000, "retry": {"base": 500, "max": 10000, "jitter": 20}}
/// {"retry": false}    a socket that is never re-attached: single-session pages, and tests
/// ```
///
/// There is no "ask are you there" knob, because asking is not the framework's (ADR 0044): a page that wants
/// proof of life says so in its own words, over its own transport.
///
/// One attribute, not five, because these numbers are one policy: a template that grows
/// `data-heartbeat` / `data-heartbeat-dead` / `data-backoff-base` / `data-backoff-max` /
/// `data-backoff-jitter` has stopped being readable, and every new knob would add another name.
/// Unknown keys are refused rather than ignored — a misspelled knob that silently does nothing is the
/// failure mode this repository keeps rejecting.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct TransportConfig {
    /// Inbound silence that means the link is gone; `0` (the default) keeps no dead window at all.
    pub dead: u64,
    /// `false` to never reconnect, `true` for the default schedule, or an object to tune it.
    pub retry: Retry,
}

impl Default for TransportConfig {
    fn default() -> Self {
        Self {
            dead: 0,
            retry: Retry::Toggle(true),
        }
    }
}

/// The `retry` arm: a switch or a schedule, never both.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(untagged)]
pub enum Retry {
    Toggle(bool),
    Spec(BackoffSpec),
}

/// The retry schedule as the page writes it.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct BackoffSpec {
    pub base: u64,
    pub max: u64,
    pub jitter: u32,
}

impl Default for BackoffSpec {
    fn default() -> Self {
        let b = Backoff::default();
        Self {
            base: b.base_ms,
            max: b.max_ms,
            jitter: b.jitter_percent,
        }
    }
}

/// What one page's transport should actually do: `None` is "this half is off".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policy {
    pub dead: Option<DeadWindow>,
    pub backoff: Option<Backoff>,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            dead: None,
            backoff: Some(Backoff::default()),
        }
    }
}

impl TransportConfig {
    /// Read the attribute. Malformed JSON or an unknown key is an error the boot turns into a mount error —
    /// never a silently different policy.
    pub fn parse(raw: &str) -> Result<Self, String> {
        serde_json::from_str(raw).map_err(|e| format!("transport policy: {e}"))
    }

    /// Resolve to the two halves, each optional.
    pub fn policy(&self) -> Result<Policy, String> {
        let dead = if self.dead == 0 {
            None
        } else {
            Some(DeadWindow { dead_ms: self.dead }.checked()?)
        };
        let backoff = match self.retry {
            Retry::Toggle(false) => None,
            Retry::Toggle(true) => Some(Backoff::default()),
            Retry::Spec(spec) => Some(Backoff {
                base_ms: spec.base,
                max_ms: spec.max,
                jitter_percent: spec.jitter,
            }),
        };
        Ok(Policy { dead, backoff })
    }
}

/// Exponential backoff with a cap and downward jitter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backoff {
    /// The first wait. Doubles per attempt.
    pub base_ms: u64,
    /// The ceiling: this is what makes the policy a policy instead of a hope. A host that keeps failing
    /// should settle into one retry per cap, not drift to minutes.
    pub max_ms: u64,
    /// Up to this percentage is *subtracted* from the computed wait, so a fleet of pages recovering from
    /// one server restart does not reconnect in lockstep.
    pub jitter_percent: u32,
}

impl Default for Backoff {
    /// 500 ms → 10 s. The first retry is quick enough to feel automatic (a dev restarts the server), and
    /// the cap is the longest a page should take to notice it is back — a minute of waiting is polite to a
    /// server that is really down and rude to a reader whose server came back ten seconds ago.
    fn default() -> Self {
        Self {
            base_ms: 500,
            max_ms: 10_000,
            jitter_percent: 20,
        }
    }
}

impl Backoff {
    /// The wait before attempt `attempt` (1-based). `roll` is the caller's random number in `0..=100`
    /// (wasm has no entropy source here worth trusting; the caller passes what it has).
    ///
    /// `attempt = 1` → `base`, 2 → `2·base`, … capped at `max`; then jitter subtracts up to
    /// `jitter_percent` of that. The result is never below `base / 2`, and never below one tick —
    /// a jittered schedule cannot collapse into a busy loop even when `base` is one.
    pub fn wait_ms(&self, attempt: u32, roll: u32) -> u64 {
        let base = self.base_ms.max(1);
        let max = self.max_ms.max(base);
        let shift = attempt.saturating_sub(1).min(32);
        let raw = base.saturating_mul(1u64 << shift).min(max);
        let pct = u64::from(self.jitter_percent.min(100));
        let cut = raw
            .saturating_mul(pct)
            .saturating_mul(u64::from(roll.min(100)))
            / 10_000;
        raw.saturating_sub(cut).max((base / 2).max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_doubles_until_the_cap() {
        let b = Backoff {
            base_ms: 500,
            max_ms: 4_000,
            jitter_percent: 0,
        };
        let waits: Vec<u64> = (1..=6).map(|n| b.wait_ms(n, 0)).collect();
        assert_eq!(waits, vec![500, 1_000, 2_000, 4_000, 4_000, 4_000]);
    }

    #[test]
    fn jitter_only_subtracts_and_never_goes_to_zero() {
        let b = Backoff::default();
        for attempt in 1..=10 {
            let exact = b.wait_ms(attempt, 0);
            let jittered = b.wait_ms(attempt, 100);
            assert!(jittered <= exact, "attempt {attempt}: {jittered} > {exact}");
            assert!(
                jittered >= b.base_ms / 2,
                "attempt {attempt}: collapsed to {jittered}"
            );
        }
        // 100 % of 20 % of 500 ms is subtracted at the worst roll.
        assert_eq!(b.wait_ms(1, 100), 400);
    }

    #[test]
    fn a_zero_base_cannot_busy_loop() {
        let b = Backoff {
            base_ms: 0,
            max_ms: 0,
            jitter_percent: 0,
        };
        assert_eq!(b.wait_ms(1, 0), 1);
    }

    #[test]
    fn a_one_tick_base_with_full_jitter_still_waits_one_tick() {
        // base=1 → base/2 = 0; a full jitter cut would floor at 0, a busy loop. The floor
        // is at least one tick even when the base is one.
        let b = Backoff {
            base_ms: 1,
            max_ms: 4,
            jitter_percent: 100,
        };
        for attempt in 1..=2 {
            let waited = b.wait_ms(attempt, 100);
            assert!(waited >= 1, "attempt {attempt} waited {waited} ms");
        }
    }

    #[test]
    fn an_absent_attribute_is_the_defaults() {
        let p = TransportConfig::parse("{}")
            .expect("parse")
            .policy()
            .expect("policy");
        assert_eq!(p, Policy::default());
        assert_eq!(p.dead, None, "no window unless the page declares one");
        assert!(
            p.backoff.is_some(),
            "retry is on unless the page says otherwise"
        );
    }

    #[test]
    fn the_window_and_the_retry_are_each_their_own_switch() {
        let no_window = TransportConfig::parse(r#"{"dead": 0}"#).unwrap();
        assert_eq!(no_window.policy().unwrap().dead, None);

        let no_retry = TransportConfig::parse(r#"{"retry": false}"#).unwrap();
        let p = no_retry.policy().unwrap();
        assert_eq!(p.backoff, None);
        assert_eq!(p.dead, None, "switching retry off must not invent a window");

        let both = TransportConfig::parse(r#"{"dead": 9000, "retry": false}"#).unwrap();
        assert_eq!(
            both.policy().unwrap(),
            Policy {
                dead: Some(DeadWindow { dead_ms: 9_000 }),
                backoff: None
            }
        );
    }

    #[test]
    fn the_schedule_can_be_written_out() {
        let cfg =
            TransportConfig::parse(r#"{"retry": {"base": 100, "max": 800, "jitter": 0}}"#).unwrap();
        let b = cfg.policy().unwrap().backoff.expect("retry on");
        assert_eq!((b.base_ms, b.max_ms, b.jitter_percent), (100, 800, 0));
        assert_eq!(b.wait_ms(4, 0), 800, "cap honoured");
        assert_eq!(cfg.policy().unwrap().dead, None);
        assert!(
            TransportConfig::parse(r#"{"retry": true}"#)
                .unwrap()
                .policy()
                .unwrap()
                .backoff
                .is_some()
        );
    }

    #[test]
    fn a_typo_is_an_error_not_a_silent_default() {
        let err = TransportConfig::parse(r#"{"hearbeats": 5000}"#).unwrap_err();
        assert!(err.contains("hearbeats"), "{err}");
        assert!(TransportConfig::parse("not json").is_err());
        // The probe knob is gone (ADR 0044, revised): a page still setting it is refused, not quietly ignored.
        let err = TransportConfig::parse(r#"{"heartbeat": 5000}"#).unwrap_err();
        assert!(err.contains("heartbeat"), "{err}");
    }

    #[test]
    fn a_zero_window_is_not_a_window() {
        assert!(DeadWindow { dead_ms: 0 }.checked().is_err());
        assert_eq!(
            DeadWindow { dead_ms: 10_000 }.checked(),
            Ok(DeadWindow { dead_ms: 10_000 })
        );
    }
}
