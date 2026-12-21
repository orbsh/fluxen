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
use serde_json::{Map, Value};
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
    /// Registration is validation, the same rule as a node template: every `$name` in the body is
    /// in `params`, every declared param is used, and — with every hole standing as an empty
    /// string — the body still parses as one action. A hole therefore fills a position a string
    /// can stand in for (`slot`, a node's `source.default`, a patch value); a whole node or rows
    /// stays written out in the body. On rejection nothing enters the table.
    pub fn register(&mut self, name: &str, params: &[&str], body: &Value) -> Result<(), String> {
        let declared: Vec<String> = params.iter().map(|p| (*p).to_string()).collect();
        if body.get("action").and_then(Value::as_str).is_none() {
            return Err(
                "body is not an action (no `action` string) — a node tree belongs in the node table"
                    .into(),
            );
        }
        let used = template::holes(body);
        if let Some(missing) = used.iter().find(|u| !declared.contains(u)) {
            return Err(format!("`${missing}` is used but not declared in params"));
        }
        if let Some(unused) = declared.iter().find(|p| !used.contains(p)) {
            return Err(format!("`{unused}` is declared but never used"));
        }
        let mut probe = body.clone();
        let blanks: Map<String, Value> = used
            .iter()
            .map(|n| (n.clone(), Value::String(String::new())))
            .collect();
        template::substitute(&mut probe, &blanks)?;
        serde_json::from_value::<Content<Accrete>>(probe)
            .map_err(|e| format!("body is not an action (holes standing as empty strings): {e}"))?;
        self.defs.insert(
            name.to_string(),
            OpTemplate {
                params: declared,
                body: body.clone(),
            },
        );
        Ok(())
    }

    /// Instantiate one parameter set: whole-value substitution, then parse the action.
    ///
    /// Only a missing name and a body that no longer parses fail; a supplied value gets no shape
    /// check of its own (the action's own parse has the last word).
    pub fn instance(
        &self,
        name: &str,
        data: &Map<String, Value>,
    ) -> Result<Content<Accrete>, String> {
        let def = self
            .defs
            .get(name)
            .ok_or_else(|| format!("op template {name:?} not registered"))?;
        let mut body = def.body.clone();
        template::substitute(&mut body, data).map_err(|e| format!("op template {name:?}: {e}"))?;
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
