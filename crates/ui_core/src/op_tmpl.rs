//! Op-level templates (ADR 0037, amended 2026-12-21): a definition is one action with
//! whole-value `$name` holes, instantiated by a frame-level `stamp` action.
//!
//! The node-level table lives in `accrete::template` (bodies are node trees, instantiated by a
//! `stamp` node inside a tree). This is the second instantiation site: the frame's action list.
//! A definition is one `Content` action; a `stamp` action's `data` is one parameter map (one
//! action) or a list of maps (a batch), spliced into the frame at the stamp's position. Nothing
//! here looks at what the expanded actions mean — the expansion is syntactic.

use accrete::Accrete;
use accrete::template;
use content::Content;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct OpTemplate {
    params: Vec<String>,
    body: Value,
}

/// The per-connection table of op templates.
#[derive(Debug, Clone, Default)]
pub struct OpTemplates {
    defs: HashMap<String, OpTemplate>,
}

impl OpTemplates {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a definition (`name` → one action with `$name` holes).
    ///
    /// Registration stores the body as given: no hole/param pairing check and no parse probe
    /// (ADR 0083). The producer owns the body; a definition that does not parse, a missing hole
    /// or a wrong value fails when a stamp instance expands. `params` is kept for introspection.
    pub fn register(&mut self, name: &str, params: &[&str], body: &accrete::Value) {
        let declared: Vec<String> = params.iter().map(|p| (*p).to_string()).collect();
        self.defs.insert(
            name.to_string(),
            OpTemplate {
                params: declared,
                body: accrete::json::to_value(body),
            },
        );
    }

    /// Instantiate one parameter set: whole-value substitution, then parse the action.
    ///
    /// Only a missing name and a body that no longer parses fail; a supplied value gets no shape
    /// check of its own (the action's own parse has the last word).
    pub fn instance(
        &self,
        name: &str,
        data: &accrete::Value,
    ) -> Result<Content<Accrete>, String> {
        let def = self
            .defs
            .get(name)
            .ok_or_else(|| format!("op template {name:?} not registered"))?;
        let data = accrete::json::to_value(data);
        let Some(params) = data.as_object() else {
            return Err(format!("op template {name:?}: data is not a parameter map"));
        };
        let mut body = def.body.clone();
        template::substitute(&mut body, params)
            .map_err(|e| format!("op template {name:?}: {e}"))?;
        serde_json::from_value::<Content<Accrete>>(body)
            .map_err(|e| format!("op template {name:?}: instance is not an action: {e}"))
    }

    /// The names a registered definition takes.
    pub fn params(&self, name: &str) -> Option<&[String]> {
        self.defs.get(name).map(|d| d.params.as_slice())
    }

    pub fn len(&self) -> usize {
        self.defs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }
}
