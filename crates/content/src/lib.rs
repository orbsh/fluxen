//! A downlink frame IS the **action list** itself (ADR 0021 decision 6): there is no envelope.
//! If the host needs its own `ev` / `sender` / `created`, it carries them in the host's own frame — the three hosts
//! (stage / prism / reflux) each have their own, and they align only at the `Content` layer.

pub mod codec;
mod wire;

/// Fluxen's own action-wire protocol version (ADR 0084). It moves when the fluxen action schema
/// changes; `acc::VERSION` belongs to acc and does not move for fluxen changes.
pub const PROTOCOL_VERSION: u8 = 44;

pub use wire::wire_vocab;

use serde::{Deserialize, Serialize};
pub use acc::Value;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Outflow {
    /// Uplink target: which target on the host the page sends this interaction to (ADR 0023). Not the same name as the downlink `slot` —
    /// uplink and downlink are not symmetric (one writes a position in the page, one invokes a host handler). `event` is not on this line.
    pub dest: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub data: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(tag = "action")]
pub enum Content<T> {
    #[serde(rename = "create")]
    Create(Influx<T>),

    #[serde(rename = "tmpl")]
    Tmpl(InfluxTmpl),

    /// Instantiate an op template in the action list (ADR 0037, amended 2026-12-21): `data` is
    /// one parameter map (one action) or a list of them (a batch, spliced in wire order at this
    /// position). The definition is an action registered by `tmpl`.
    #[serde(rename = "stamp")]
    Stamp(StampOp),

    #[serde(rename = "set")]
    Set(SetOp<T>),

    /// Append a row to the list slot `slot` (ADR 0005, ex-join minus its
    /// merge role). Row identity lives in the data (`data.id`); the renderer
    /// rejects duplicate row ids.
    #[serde(rename = "append")]
    Append(AppendOp<T>),

    /// Remove the row `id` from the list slot `slot`.
    #[serde(rename = "remove")]
    Remove(RemoveOp),

    /// Move the row `id` — which is already in the list — to another place in the same list
    /// (ADR 0005). The row is not rebuilt: the list's order changes, and the renderer's keyed
    /// diff reuses the node, so its focus, its animation and its scroll position survive the
    /// move. A row that is not there is refused, the same boundary `append` draws against a
    /// duplicate id; there is no `move` that creates a row.
    #[serde(rename = "move")]
    Move(MoveOp),

    /// Replace the rows strictly under the parent `path` of list slot `slot` (ADR 0116 §5).
    /// Root fill (empty path) replaces the whole list. Token, when present, must match the latest
    /// outstanding ask for `(slot, path)`; stale answers are ignored.
    #[serde(rename = "fill")]
    Fill(FillOp<T>),

    /// Value-domain update addressed by JSON Pointer (ADR 0005).
    /// Plane: `slot == ""` → layout root; `id` set → that list row;
    /// otherwise → the named data slot.
    #[serde(rename = "patch")]
    Patch(PatchOp),

    #[serde(rename = "empty")]
    #[default]
    Empty,
}

/// The payload of a `set`: one node, a whole list of rows, or absence. The three forms are a
/// closed enum in the schema, not an open `Value` — the node trees inside use the typed
/// `Accrete` encoding (positional fields, kind ids), never field-name maps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[serde(bound(serialize = "T: Serialize", deserialize = "T: Deserialize<'de>"))]
pub enum SetData<T> {
    Rows(Vec<T>),
    Node(T),
}

/// One slot written whole (ADR 0005, ADR 0067). The payload's shape names the table, so the action
/// needs no kind of its own:
///
/// ```text
/// data: {type: …}      one accrete node into the data table
/// data: [{type: …}]    the rows of a list slot, `[]` included
/// data: null / absent  the name leaves every table, so whatever the drawing declares as its
///                      default shows again
/// ```
///
/// The third form is what `drop` used to be: an empty slot and a slot nobody wrote are one state,
/// because the drawing fills both with its default content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(bound(serialize = "T: Serialize", deserialize = "T: Deserialize<'de>"))]
pub struct SetOp<T> {
    /// `create` addresses the layout root with `slot: ""` (the same convention `patch` uses);
    /// `set` names a slot — which table it lands in is the payload's business.
    pub slot: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<SetData<T>>,
}

/// Which table a name lives in. A name can exist in more than one domain at once (`list`, `data`,
/// `value` are separate maps), so the wire says which one it means instead of guessing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SlotKind {
    List,
    Data,
    Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(bound(serialize = "T: Serialize", deserialize = "T: Deserialize<'de>"))]
pub struct AppendOp<T> {
    /// The list slot this row lands in — named `slot`, not `event`: the wire has
    /// exactly one meaning per word, and an *event* is the uplink's name
    /// (`Outflow.dest`), never an address inside the tree.
    pub slot: String,
    /// Parent address for a path-keyed tree list (ADR 0116 §6). Absent = root.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<String>,
    /// The landing spot (ADR 0005). 0 = the end (the default, i.e. an append); a positive number counts inward from the **tail** (+1 = before the last one,
    /// +len = the head); a negative number counts inward from the **head** (-1 = the head). Out of domain is rejected by the renderer, see `append_index`.
    ///
    /// The direction is deliberate: indices always count inward from this operation's own anchor end — append is anchored at the tail, so positive numbers walk toward the head;
    /// an insert anchored at the head has the opposite sign.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub position: i64,
    /// One row, or several of them (`data: {…}` / `data: [{…}, …]`). The verb says *add*, the shape
    /// says *how many* (ADR 0067, amended 2026-12-13): a batch lands contiguously, in wire order,
    /// starting at `position`. It is one write — the list is copied and diffed once, not once per row
    /// — which is what makes a producer's own batching (or the server's) worth doing.
    #[serde(deserialize_with = "one_or_many", serialize_with = "many_as_one")]
    pub data: Vec<T>,
}

/// Subtree replacement for a list slot (ADR 0116 §5): rows under `path` (parent path segments;
/// empty = root) are replaced atomically. Every incoming row id must sit strictly under the
/// parent prefix, and duplicate ids are refused; an optional `token` must match the latest
/// outstanding ask for `(slot, path)` or the fill is ignored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(bound(serialize = "T: Serialize", deserialize = "T: Deserialize<'de>"))]
pub struct FillOp<T> {
    pub slot: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<String>,
    #[serde(deserialize_with = "one_or_many", serialize_with = "many_as_one")]
    pub data: Vec<T>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
}

/// The wire's one-or-many shape: `{…}` is one item, `[{…}, …]` is several. Two things use it today —
/// `append`'s `data` (one row or a batch) and the YAML carrier's frame (one action or an array) — so
/// both spellings live here, once, instead of one per call site.
///
/// `Many` is tried first: with a permissive `T` (a bare `Value`) an array would otherwise satisfy
/// `One` and become a single item.
pub fn one_or_many<'de, D, T>(d: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany<T> {
        Many(Vec<T>),
        One(T),
    }
    Ok(match OneOrMany::deserialize(d)? {
        OneOrMany::Many(v) => v,
        OneOrMany::One(t) => vec![t],
    })
}

/// The other direction: one item goes on the wire as itself, so a single append (or a single-action
/// file) keeps the shape it always had; two or more go as an array.
pub fn many_as_one<S, T>(rows: &[T], s: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
    T: Serialize,
{
    match rows {
        [one] => one.serialize(s),
        many => many.serialize(s),
    }
}

/// Absent means 0 (the end): when the position carries no information the field is not written into the frame — `position: 0` is redundant with the default.
fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// Which index in the list a row lands at: `len` is the current row count, `position` is the number on the wire.
///
/// | position | landing spot |
/// |---|---|
/// | `0` | the end (append, default) |
/// | `+n` (`1..=len`) | before the n-th position counting inward from the tail (`+1` = before the last one, `+len` = the head) |
/// | `-n` (`1..=len`) | before the n-th position counting inward from the head (`-1` = the head, `-len` = before the last one) |
///
/// Out of domain returns `None`: the caller rejects the operation and counts it, it does **not** clamp — clamping would put the row where the caller did not ask
/// for, and that is a silent downgrade. Note that it is off by one from the familiar `Vec::insert(i)` / `list.insert(i)`: there the
/// `i` is an array index, while the number here is the n-th position counted from the anchor end.
pub fn append_index(len: usize, position: i64) -> Option<usize> {
    match position {
        0 => Some(len),
        n if n > 0 => usize::try_from(n).ok().and_then(|k| len.checked_sub(k)),
        n => n
            .checked_neg()
            .and_then(|k| usize::try_from(k).ok())
            .and_then(|k| k.checked_sub(1))
            .filter(|spot| *spot < len),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct RemoveOp {
    pub slot: String,
    /// Parent address (ADR 0116 §6). Absent = root.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<String>,
    pub id: String,
}

/// One row's new place in a list it is already in (ADR 0005).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct MoveOp {
    pub slot: String,
    /// Parent address (ADR 0116 §6). Absent = root.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<String>,
    /// The row: its `data.id`. A row with no id cannot be moved — there is nothing to name.
    pub id: String,
    /// The landing spot, in `append`'s vocabulary: `0` = the end, a positive number counts inward
    /// from the tail, a negative one inward from the head. The count is taken on the list **with
    /// the row lifted out** — otherwise "counted before the row came out" and "counted after"
    /// would both be defensible, and the implementation and the reader would disagree. That is one
    /// position fewer than `append` has, which sees the list as it is; see `move_index`.
    ///
    /// Always written, `0` included: for `append` the default *is* the end, while here the end is
    /// one of many places a row can be sent, so leaving it out would read as "no opinion" where the
    /// operation has nothing else to say.
    pub position: i64,
}

/// Which index a row lands at when it is moved: `len` is the list's row count **with the row still
/// in it** (so the row must exist: `len >= 1`), and `position` is the number on the wire.
///
/// The row is lifted out first, so the count runs over `len - 1` positions — one fewer than
/// `append`'s domain. With ten rows, "send the last one to the front" is `-1`, and "send the first
/// one to the end" is `0`; `+1` is second from the end of the lifted list, which is where `+1`
/// lands an `append` too.
///
/// Out of domain returns `None` and the caller refuses the operation — the same rule `append_index`
/// states, for the same reason: clamping would put the row where nobody asked.
pub fn move_index(len: usize, position: i64) -> Option<usize> {
    len.checked_sub(1)
        .and_then(|lifted| append_index(lifted, position))
}

/// Patch write semantics (ADR 0005). `Replace` swaps the pointed value;
/// `Append` extends a string / pushes into an array (the token-stream job
/// of the retired positional Concat).
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub enum PatchKind {
    #[serde(rename = "replace")]
    #[default]
    Replace,
    #[serde(rename = "append")]
    Append,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatchOp {
    pub slot: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// JSON Pointer (RFC 6901) into the target node's WIRE shape — the
    /// field vocabulary external producers see, no second path syntax.
    pub path: String,
    pub op: PatchKind,
    pub value: Value,
}

/// One frame-level template instance: the `name` of a template registered by `tmpl` whose body
/// is an action, and its parameters — one map for one action, a list of maps for a batch
/// (`one_or_many`, the same shape `append`'s `data` uses: `{…}` and `[{…}]` are the same thing).
/// The rows carry their own schema on the wire (ADR 0083): explicit `schema` or inferred from
/// `data[0]`; the schema is a wire header, not part of the decoded action's JSON shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StampOp {
    pub name: String,
    #[serde(deserialize_with = "one_or_many", serialize_with = "many_as_one")]
    pub data: Vec<Value>,
    #[serde(default, skip_serializing, deserialize_with = "deserialize_schema")]
    pub schema: Option<acc::Spec>,
}

fn deserialize_schema<'de, D>(deserializer: D) -> Result<Option<acc::Spec>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    match value {
        None => Ok(None),
        Some(value) => acc::Spec::from_value(&value)
            .map(Some)
            .map_err(serde::de::Error::custom),
    }
}

/// Registration of a template definition (ADR 0037). For a node template `data` is the node
/// tree itself; for an op template it is one action with the same whole-value `$name` holes —
/// the two are told apart by the body's tag (`type` vs `action`). A definition used to be a
/// JSON *string* with `{{key}}` holes; that form is refused (see
/// `accrete::template::Templates::register`), because a value with a quote in it used to break
/// the body and nothing about the text could be checked at registration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct InfluxTmpl {
    pub name: String,
    /// The names the definition takes: every `$name` in `data` is one of these, and
    /// every one of these is used.
    #[serde(default)]
    pub params: Vec<String>,
    pub data: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Influx<T> {
    /// `create` addresses the layout root with `slot: ""` (the same convention `set` and `patch`
    /// use). The root is a single node, so `T` stays a node here.
    pub slot: String,
    pub data: T,
}
