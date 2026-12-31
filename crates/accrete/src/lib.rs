#[cfg(feature = "schema")]
use schemars::JsonSchema;
#[cfg(feature = "classify")]
pub mod classify;
#[cfg(feature = "classify")]
use classify::Classify;
pub mod path;
#[cfg(feature = "ops")]
pub mod template;
use acc_derive::AccWire;
#[cfg(any(feature = "ops", feature = "classify"))]
use accrete_macro::AccreteOps;
#[cfg(any(feature = "ops", feature = "classify"))]
use accrete_macro::{ClassifyAccrete, ClassifyAttrs, ClassifyVariant};

pub use acc::Value;
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use std::collections::HashMap;
use std::fmt::Debug;

#[cfg(feature = "ops")]
pub trait AccreteOps {
    fn get_type(&self) -> &str;
    /// Component metadata: does this component's root default to a vertical cell (`col`) when its
    /// attrs do not say `horizontal: true`? Declared on the component type, not inferred from a
    /// renderer-side list of type names; default is false.
    fn default_col(&self) -> bool {
        false
    }
    fn borrow_children(&self) -> Option<&Vec<Accrete>>;
    fn borrow_children_mut(&mut self) -> Option<&mut Vec<Accrete>>;
    fn set_children(&mut self, accrete: Vec<Accrete>);
    fn borrow_attrs(&self) -> Option<&dyn Classify>;
    fn borrow_attrs_mut(&mut self) -> Option<&mut dyn Classify>;
    /// The two channels (ADR 0031 §2). A node that accepts neither answers None,
    /// which is what makes "a channel this node does not take" a frame error.
    fn get_source(&self) -> Option<&Source> {
        None
    }
    fn get_sink(&self) -> Option<&Sink> {
        None
    }
    /// ADR 0117 value/dest views: migrated nodes answer from `slot.value`/`dest.value`;
    /// legacy nodes fall back to their `source`/`sink` fields.
    fn value_source(&self) -> Option<Source> {
        self.get_source().cloned()
    }
    fn value_sink(&self) -> Option<Sink> {
        self.get_sink().cloned()
    }
    /// The ADR 0117 channel maps; nodes migrated to `slot`/`dest` answer here.
    fn get_slot_map(&self) -> Option<&SlotMap> {
        None
    }
    fn get_dest_map(&self) -> Option<&DestMap> {
        None
    }
    fn get_id(&self) -> &Option<String>;
}

/// `wrap()` names the enum a variant payload becomes (the `AccreteOps` derive emits one impl per
/// variant). `WrapOps`, not `Wrap`: `Wrap` was `tiles`' old line axis and is a trait and an enum
/// cannot share the type namespace.
#[cfg(feature = "ops")]
pub trait WrapOps {
    type Target;
    fn wrap(self) -> Self::Target;
}

/// The form a value arrives in: an `<input>` element's own type (ADR 0032 §2). One behaviour with
/// different forms and limits — every arm of this enum fills a box in, and the differences are
/// cosmetic (a box that hides its text, a box with steppers) plus the parse.
///
/// Contrast `PickerKind`, the other way to keep a word table small (ADR 0050): there one name
/// covers several *different* components.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[derive(AccWire)]
pub enum InputKind {
    #[allow(non_camel_case_types)]
    bool,
    #[allow(non_camel_case_types)]
    number,
    #[default]
    #[allow(non_camel_case_types)]
    text,
    #[allow(non_camel_case_types)]
    password,
    #[allow(non_camel_case_types)]
    button,
    #[allow(non_camel_case_types)]
    submit,
}

impl InputKind {
    /// The `type` an `<input>` element takes.
    pub fn input_type(&self) -> &'static str {
        match self {
            Self::bool => "checkbox",
            Self::number => "number",
            Self::text => "text",
            Self::password => "password",
            Self::button => "button",
            Self::submit => "submit",
        }
    }

    pub fn is_bool(&self) -> bool {
        matches!(self, Self::bool)
    }

    pub fn is_number(&self) -> bool {
        matches!(self, Self::number)
    }

    /// What an empty field packs. A number is **null**: "not written" is not zero, and turning one
    /// into the other is how a page sets a value nobody typed.
    pub fn default_value(&self) -> Value {
        match self {
            Self::number => Value::Null,
            Self::bool => Value::Bool(false),
            _ => Value::Str(String::new()),
        }
    }
}

/// How a picker takes its value (ADR 0050). A picker is several components under one name — a menu,
/// a slider, a switch — so unlike `InputKind` its kind carries the domain: an interval for the
/// slider, a word list for the menu, nothing at all for the switch.
///
/// The wire keeps the asymmetry, because the asymmetry carries information: a kind that declares
/// nothing is a bare word, and a kind that declares something is a map with a `type`.
///
/// ```text
/// kind: bool
/// kind: text
/// kind: {type: number, min: 0, max: 64, step: 1}
/// kind: {type: text, candidates: [solid, dashed]}
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(untagged)]
#[derive(AccWire)]
pub enum PickerKind {
    /// Nothing to declare: which component it is, is the whole answer.
    Bare(PickerBare),
    /// A component that states its domain.
    Stated(PickerStated),
}

/// The picker kinds with no parameters.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
#[derive(AccWire)]
pub enum PickerBare {
    /// A menu of options — the picker as it has always been. Which options is the `options` slot's
    /// business, not the kind's.
    #[default]
    Text,
    /// Two values, and there is nothing to say about them. The switch.
    Bool,
}

/// The language a `datetime` picker draws its words in (ADR 0085). Chinese is the default: the
/// weekday row, the month title and the placeholders are chrome the page does not supply.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
#[derive(AccWire)]
pub enum DateTimeLang {
    #[default]
    Zh,
    En,
}

/// How fine a `datetime` picker is (ADR 0085). `date` is the coarsest (a day), `second` the finest
/// (a full RFC 3339 timestamp); the precision decides which wheels the time panel shows and which
/// parts of the value the control writes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
#[derive(AccWire)]
pub enum DateTimePrecision {
    Date,
    Hour,
    Minute,
    #[default]
    Second,
}

impl DateTimePrecision {
    /// True when this precision shows a time panel at all: `date` is the day only.
    pub fn has_time(self) -> bool {
        !matches!(self, Self::Date)
    }
}

/// The picker kinds that declare their domain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(tag = "type", rename_all = "lowercase")]
#[derive(AccWire)]
pub enum PickerStated {
    /// An interval — the slider. `min` and `max` are not optional: a slider that does not say which
    /// numbers it takes is the control that quietly accepts 99.5 and loses it later.
    ///
    /// `step: None` is a continuous choice: a smooth drag, a slider with no detents. HTML refuses a
    /// step of zero, so a declared `0` reads back as `None` rather than as a divide-by-nothing.
    ///
    /// `unit` is the sign that stands for one step — an SVG definition, or a link to one. Give it and
    /// the interval is drawn as its notches, each carrying its number, instead of as a slider: a
    /// ladder of five stars says "importance, five levels" where a track says "somewhere between".
    /// Absent, the component is the slider it always was. A notched ladder has to land on whole
    /// numbers (a step of 1 unless declared otherwise) — half a star is not a thing the sign can show.
    Number {
        min: f64,
        max: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
        /// The colour of the control and of the run it lights — ONE colour for both, because the chip
        /// and the rungs are the same control saying the same thing: chip = the value, rungs = the
        /// scale it is read on.
        ///
        /// It is a **semantic** colour, not a theme one: the accent is "this page's voice", a tint is
        /// "what this number is about" — urgency is red the way a warning is red, importance is amber
        /// the way a mark is amber. A new semantics is allowed to bring its own colour, so the value
        /// is a plain CSS colour and any of the three forms is taken: `#cc241d`, `oklch(0.6 0.2 30)`,
        /// or `var(--error)` — a reference to a token the page already has, which is how a control
        /// follows a palette it was not told about.
        ///
        /// Absent, the page's accent. A value carrying `;` or braces is ignored (it would leave the
        /// declaration it is written into). A mark with no value on it stays muted either way: the
        /// colour is the state, so a control nobody has touched must not glow.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tint: Option<String>,
        /// One click takes the value away and keeps it; the next click puts it back.
        ///
        /// Not the same gesture as clicking the notch already held (which is how every ladder clears,
        /// and which asks you to aim at the notch you are on): `quick` makes the HEAD the toggle, so a
        /// value can be dropped and restored without looking at the scale. That is what a filter wants
        /// — out of the way in one click, back exactly where it was in another.
        ///
        /// The kept value is this control's own, never sent anywhere: it is the memory of a gesture,
        /// not a second value. Toggling while a value is held overwrites it, so what comes back is
        /// always the value that was just put away.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quick: Option<bool>,
    },
    /// A colour field — the whole `L C H` triple a colour member reads, packed as one string, so the
    /// picker and the value stay one thing and nothing downstream has to know a colour picker was
    /// involved (ADR 0052). It is a picker, not a node of its own: what it picks is three numbers,
    /// and the three rows that pick them are the same number rows every other picker draws.
    Color {},
    /// A date-time field (ADR 0085): the value is RFC 3339 text, one string for a point or a
    /// `[start, end]` pair for a range. `lang` chooses the calendar's words, `precision` decides
    /// how finely it is written (coarsest `date`, finest `second`), and `range` draws two panels
    /// side by side instead of one.
    DateTime {
        #[serde(default)]
        lang: DateTimeLang,
        #[serde(default)]
        range: bool,
        #[serde(default)]
        precision: DateTimePrecision,
    },
    /// A menu with a closed word list spelled in the frame. An empty list is a menu whose options
    /// come from the slot alone, which is why it stays off the wire.
    Text {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        candidates: Vec<String>,
    },
    /// A switch that says which of its two values is which. The array IS the pairing — index 0 is
    /// `false`, index 1 is `true` — so a page cannot name one word and leave the other out. A bare
    /// `bool` remains legal and means an unlabelled switch: the asymmetry the kinds rest on is
    /// "a bare word declares nothing, a map declares something", and labels are something.
    Bool {
        /// `[off, on]` — the two words the switch shows, in the order it reads them.
        labels: [String; 2],
    },
}

impl Default for PickerKind {
    /// A picker that says nothing is a menu — the same thing `kind` absent has always meant.
    fn default() -> Self {
        Self::Bare(PickerBare::Text)
    }
}

impl PickerKind {
    pub fn is_bool(&self) -> bool {
        matches!(
            self,
            Self::Bare(PickerBare::Bool) | Self::Stated(PickerStated::Bool { .. })
        )
    }

    /// The switch's two words, `[off, on]`, when the frame gave them.
    pub fn labels(&self) -> Option<[String; 2]> {
        match self {
            Self::Stated(PickerStated::Bool { labels }) => Some(labels.clone()),
            _ => None,
        }
    }

    pub fn is_menu(&self) -> bool {
        matches!(
            self,
            Self::Bare(PickerBare::Text) | Self::Stated(PickerStated::Text { .. })
        )
    }

    pub fn is_number(&self) -> bool {
        matches!(self, Self::Stated(PickerStated::Number { .. }))
    }

    /// The interval a slider admits, with a non-positive step read as "no step". `None` for the
    /// kinds that have no interval to give.
    pub fn numbers(&self) -> Option<(f64, f64, Option<f64>)> {
        match self {
            Self::Stated(PickerStated::Number { min, max, step, .. }) => {
                Some((*min, *max, step.filter(|s| *s > 0.0)))
            }
            _ => None,
        }
    }

    /// The sign that stands for one step of the interval, when the frame gave one. Its presence is
    /// what makes the interval a ladder of notches rather than a slider — the component follows the
    /// declaration, so the page says "levels" by saying it has a sign for a level.
    pub fn unit(&self) -> Option<&str> {
        match self {
            Self::Stated(PickerStated::Number { unit, .. }) => unit.as_deref(),
            _ => None,
        }
    }

    pub fn is_color(&self) -> bool {
        matches!(self, Self::Stated(PickerStated::Color { .. }))
    }

    pub fn is_datetime(&self) -> bool {
        matches!(self, Self::Stated(PickerStated::DateTime { .. }))
    }

    /// The closed word list, when the kind declares one.
    pub fn word_list(&self) -> &[String] {
        match self {
            Self::Stated(PickerStated::Text { candidates }) => candidates,
            _ => &[],
        }
    }
}

/// Where a value is authoritative (ADR 0031 §1). The store is chosen by this
/// field, not by a separate variant: `local` lives in the page's own value
/// plane, `remote` on the side that owns the session, `both` assigns locally
/// and mirrors the change up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
#[derive(AccWire)]
pub enum Scope {
    #[default]
    Remote,
    Local,
    Both,
}

impl Scope {
    /// Absent on the wire: `remote` is what every frame that says nothing means.
    fn is_remote(s: &Scope) -> bool {
        *s == Scope::Remote
    }

    /// True when the value lives in this page (ADR 0031 §1: local and both).
    pub fn local(self) -> bool {
        matches!(self, Self::Local | Self::Both)
    }

    /// True when the value reaches the far side (remote and both).
    pub fn remote(self) -> bool {
        matches!(self, Self::Remote | Self::Both)
    }
}

/// The read direction of one value (ADR 0031 §1-2, ADR 0039): where it comes from, who is authoritative,
/// which member of it, and what to show when there is none.
///
/// No `slot` means the value is a literal: `default` *is* the value (that is what the retired
/// `kind: default` said). With a slot, `default` is what to use while the slot is still empty.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct Source {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    #[serde(default, skip_serializing_if = "Scope::is_remote")]
    pub scope: Scope,
    /// A data path expression over the slot's value (ADR 0106): a string expression (`$.a.b`) or a
    /// JSON literal template (`{a: "$.b"}`) evaluated with `$` bound to the value the channel
    /// carries. The shape belongs to the producer, the read adapts it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<serde_json::Value>"))]
    pub path: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<serde_json::Value>"))]
    pub default: Option<Value>,
}

/// The write direction of one value: where it goes, and who is authoritative about it. No `default` — a write
/// has no use for a value it does not have.
///
/// `dest` is the word ADR 0023 chose for an uplink target, and it is what an outflow calls the same address
/// (`Outflow { dest, id?, data }`), so the emit no longer translates between two names for one thing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct Sink {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dest: Option<String>,
    #[serde(default, skip_serializing_if = "Scope::is_remote")]
    pub scope: Scope,
    /// Local half only (ADR 0106): merge the payload object's members into the root of the `vals`
    /// slot value (siblings kept; a `null` member removes that key), instead of storing the
    /// `Outflow {dest, id?, data}` event wrapper. Refused on a remote-only sink.
    #[serde(default, skip_serializing_if = "is_false")]
    pub merge: bool,
}

/// One read channel of the slot/dest map shape (ADR 0117): `name` is the slot name;
/// absent `name` means the literal `default`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct SlotBind {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<Scope>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<serde_json::Value>"))]
    pub path: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<serde_json::Value>"))]
    pub default: Option<Value>,
}

/// One write channel of the slot/dest map shape (ADR 0117): `name` is the destination route;
/// the emitting node keeps its own `id` outside this binding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct DestBind {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Scope::is_remote")]
    pub scope: Scope,
    #[serde(default, skip_serializing_if = "is_false")]
    pub merge: bool,
}

/// A node's `slot` map: channel name → read binding. Typed ordered map (ADR 0117 / acc ADR-0021):
/// `acc::Map<SlotBind>` keeps insertion order and encodes as a declared map cell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "schema", schemars(with = "std::collections::BTreeMap<String, SlotBind>"))]
#[serde(transparent)]
#[derive(AccWire)]
pub struct SlotMap(pub acc::Map<SlotBind>);

/// A node's `dest` map: event name → write binding. Typed ordered map (ADR 0117 / acc ADR-0021).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "schema", schemars(with = "std::collections::BTreeMap<String, DestBind>"))]
#[serde(transparent)]
#[derive(AccWire)]
pub struct DestMap(pub acc::Map<DestBind>);

impl SlotBind {
    /// Compatibility view for renderer hooks not yet migrated to `slot` maps.
    pub fn to_source(&self) -> Source {
        Source {
            slot: self.name.clone(),
            scope: self.scope.unwrap_or_default(),
            path: self.path.clone(),
            default: self.default.clone(),
        }
    }
}

impl DestBind {
    pub fn to_sink(&self) -> Sink {
        Sink { dest: self.name.clone(), scope: self.scope, merge: self.merge }
    }
}

impl SlotMap {
    pub fn from_source(channel: &str, source: &Source) -> Self {
        let mut map = acc::Map::new();
        map.insert(
            channel,
            SlotBind {
                name: source.slot.clone(),
                scope: (source.scope != Scope::Remote).then_some(source.scope),
                path: source.path.clone(),
                default: source.default.clone(),
            },
        );
        Self(map)
    }

    pub fn from_map(map: acc::Map<SlotBind>) -> Self {
        Self(map)
    }

    /// Read one channel binding by its component channel name.
    pub fn bind(&self, channel: &str) -> Option<SlotBind> {
        self.0.get(channel).cloned()
    }

    pub fn to_source(&self, channel: &str) -> Option<Source> {
        self.bind(channel).map(|b| b.to_source())
    }
}

impl DestMap {
    pub fn from_map(map: acc::Map<DestBind>) -> Self {
        Self(map)
    }

    pub fn bind(&self, event: &str) -> Option<DestBind> {
        self.0.get(event).cloned()
    }

    pub fn to_sink(&self, event: &str) -> Option<Sink> {
        self.bind(event).map(|b| b.to_sink())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(any(feature = "ops", feature = "classify"), derive(ClassifyAttrs))]
#[derive(AccWire)]
pub struct ClassAttr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// The container's own layout direction (same field as FrameAttr; ADR 0010 defect fix:
    /// previously only Case knew about horizontal, so the col class of select/rack could not be
    /// overridden by its own attrs — the parent case's horizontal only governed the parent div).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub horizontal: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(any(feature = "ops", feature = "classify"), derive(ClassifyAttrs))]
#[derive(AccWire)]
pub struct SizeAttr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[derive(AccWire)]
pub enum PosH {
    #[allow(non_camel_case_types)]
    left(String),
    #[allow(non_camel_case_types)]
    right(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[derive(AccWire)]
pub enum PosV {
    #[allow(non_camel_case_types)]
    top(String),
    #[allow(non_camel_case_types)]
    bottom(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(any(feature = "ops", feature = "classify"), derive(ClassifyAttrs))]
#[derive(AccWire)]
pub struct PositionAttr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub h: Option<PosH>,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub v: Option<PosV>,
}

/// One axis of a two-axis spot: where a thing sits on the horizontal axis (ADR 0097).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
#[derive(AccWire)]
pub enum SpotH {
    Left,
    Center,
    Right,
}

/// One axis of a two-axis spot: where a thing sits on the vertical axis (ADR 0097).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
#[derive(AccWire)]
pub enum SpotV {
    Top,
    Center,
    Bottom,
}

/// A two-axis relative placement (ADR 0097): one choice on each axis. The nine combinations are the
/// four corners, the four edge centres and the centre. The wire shape names both axes
/// (`{h: left, v: top}`); there is no `U|D|L|R` spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[derive(AccWire)]
pub struct Spot {
    pub h: SpotH,
    pub v: SpotV,
}

impl Spot {
    pub const ANCHOR_DEFAULT: Spot = Spot {
        h: SpotH::Left,
        v: SpotV::Bottom,
    };
    pub const DRAWER_DEFAULT: Spot = Spot {
        h: SpotH::Left,
        v: SpotV::Center,
    };

    /// The short token the stylesheet reads: vertical character then horizontal (`tl`, `bc`, ...).
    pub fn key(self) -> &'static str {
        match (self.v, self.h) {
            (SpotV::Top, SpotH::Left) => "tl",
            (SpotV::Top, SpotH::Center) => "tc",
            (SpotV::Top, SpotH::Right) => "tr",
            (SpotV::Center, SpotH::Left) => "cl",
            (SpotV::Center, SpotH::Center) => "cc",
            (SpotV::Center, SpotH::Right) => "cr",
            (SpotV::Bottom, SpotH::Left) => "bl",
            (SpotV::Bottom, SpotH::Center) => "bc",
            (SpotV::Bottom, SpotH::Right) => "br",
        }
    }
}

/// A dynamic attribute bag for `Addon`: the host applies each member to the placeholder DOM
/// element verbatim. The core does not interpret any key; `class` and `style` are ordinary
/// attributes here, not a typed size/class vocabulary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(transparent)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[derive(AccWire)]
pub struct AddonAttrs(
    #[cfg_attr(
        feature = "schema",
        schemars(with = "serde_json::Map<String, serde_json::Value>")
    )]
    pub Value,
);

#[cfg(feature = "classify")]
impl classify::Classify for AddonAttrs {
    fn get_class(&self) -> &Option<Vec<String>> {
        &None
    }

    fn add_class(&mut self, _class: &str) {}

    fn get_role(&self) -> &Option<String> {
        &None
    }

    fn delete_class(&mut self, _class: &str) {}

    fn is_horizontal(&self) -> bool {
        false
    }
}

/// An in-place mount container for an external render module (ADR 0007, renamed to Addon).
/// The core does not interpret `data` — payload semantics belong entirely to the module. The
/// placeholder element is named by `element`; its attributes are the dynamic `attrs` bag, applied
/// verbatim. `data` and `sink` are the Accrete-side declaration of the two data directions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[derive(AccWire)]
pub struct Addon {
    /// The address of the ES module on the CDN (exports the mount/update/resize/unmount contract).
    pub url: String,
    /// The placeholder element the host creates. Absent = `div`; `canvas` creates a canvas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element: Option<String>,
    /// Dynamic DOM attributes, applied as-is to the placeholder. `id` is owned by the host and
    /// is ignored here; `class`/`style` are ordinary attributes, not typed size/class fields.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<AddonAttrs>,
    /// The **dynamic bag** of module-private options (ADR 0017): renderer configuration the core
    /// does not know, handed to the module's `mount(el, data, host, options)` as it is, interpreting
    /// not one key. Absent/Null = `{}`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<serde_json::Value>"))]
    pub options: Option<Value>,
    /// ADR 0117 channel maps: `data` (initial snapshot, old `data`/source) and `updates` (delta rows).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotMap>,
    /// ADR 0117 uplink map: `value` (old sink from `host.send`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dest: Option<DestMap>,
}

impl Addon {
    pub fn data_source(&self) -> Option<Source> {
        self.slot.as_ref().and_then(|m| m.to_source("data"))
    }
    pub fn updates_source(&self) -> Option<Source> {
        self.slot.as_ref().and_then(|m| m.to_source("updates"))
    }
}

/// A data-only node: its value is for a consumer that reads the slot (an `Addon`), not for the
/// renderer. It has no DOM, no id, and no attributes. The renderer returns an empty view so a
/// misplaced payload cannot become a visible element.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[derive(AccWire)]
pub struct Payload {
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(with = "serde_json::Value"))]
    pub value: Value,
}

/// Where a frame's body sits relative to its head (ADR 0089). `inline` takes layout; `anchor`
/// floats beside the head; `viewport` covers the viewport (modal or drawer).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
#[derive(AccWire)]
pub enum Place {
    #[default]
    Inline,
    Anchor,
    Viewport,
}

/// A frame body's visibility state (ADR 0089). The state is explicit — never inferred from the
/// body slot being empty.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(untagged)]
#[derive(AccWire)]
pub enum Open {
    /// Literal: always shown / always hidden, no toggle.
    Fixed(bool),
    /// A local switch, with its initial state.
    Toggle(ToggleOpen),
    /// A boolean read channel (literal default or slot).
    Bound(Source),
}

/// Static `open` configuration (ADR 0117): Fixed/Toggle stay attrs, Bound moved to `slot.open`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(untagged)]
#[derive(AccWire)]
pub enum OpenAttr {
    Fixed(bool),
    Toggle(ToggleOpen),
}

/// Local toggle state (`open: {toggle: false}`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct ToggleOpen {
    pub toggle: bool,
}

fn is_default_place(p: &Place) -> bool {
    *p == Place::Inline
}

/// The modifier paired with Enter for an `enter` submit trigger (ADR 0032 §5). Absent keeps the
/// plain Enter chord; naming one moves that loom's trigger to modifier + Enter, so plain Enter no
/// longer reaches it (and a multiline field keeps its native newline).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[derive(AccWire)]
pub enum EnterModifier {
    #[allow(non_camel_case_types)]
    ctrl,
    #[allow(non_camel_case_types)]
    alt,
    #[allow(non_camel_case_types)]
    shift,
}

/// When a loom sends (ADR 0032). The modes combine, so the attribute is a
/// set: `[enter, button]` is a chat box, `[change]` packs as the user types.
/// This is timing — a different axis from `scope`, which says where a value
/// lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
#[derive(AccWire)]
pub enum SubmitMode {
    #[default]
    Enter,
    Button,
    Change,
}

/// A bare string or a list on the wire: `submit: enter` and `submit: [enter]`
/// say the same thing, so the one-mode case (nearly every frame) does not have
/// to remember the list syntax.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(untagged)]
#[derive(AccWire)]
pub enum SubmitSet {
    One(SubmitMode),
    Many(Vec<SubmitMode>),
}

impl Default for SubmitSet {
    /// `[enter]` — the shape a loom has when it says nothing.
    fn default() -> Self {
        Self::Many(vec![SubmitMode::Enter])
    }
}

impl SubmitSet {
    pub fn modes(&self) -> &[SubmitMode] {
        match self {
            Self::One(m) => std::slice::from_ref(m),
            Self::Many(v) => v,
        }
    }

    pub fn has(&self, mode: SubmitMode) -> bool {
        self.modes().contains(&mode)
    }
}

/// How a field's change reaches the loom (ADR 0032 §8). The keystroke updates the field's own copy at
/// once — what this decides is when the *loom* hears about it, which is what `submit: [change]` turns
/// into frames. Closed, and one arm at a time: debounce and throttle answer different questions (wait
/// for quiet, or keep a cadence), and a frame asking for both is asking for a shape nobody wants.
///
/// Absent means `{debounce: 250}`: typing stays instant (the display is the field's own signal), while
/// a per-keystroke `[change]` submit becomes one frame per pause instead of one frame per letter —
/// without it a `sends: 1` loom spends its only send on the first character. `{debounce: 0}` is the
/// way back to "every keystroke, at once".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(untagged)]
#[derive(AccWire)]
pub enum Emit {
    Debounce(Debounce),
    Throttle(Throttle),
}

impl Default for Emit {
    /// `{debounce: 250}` — what a field does when it says nothing.
    fn default() -> Self {
        Self::Debounce(Debounce { debounce: 250 })
    }
}

impl Emit {
    /// The window in milliseconds. `0` means "now": debounce then notifies on the keystroke itself,
    /// throttle then has no window to speak of.
    pub fn millis(self) -> u32 {
        match self {
            Self::Debounce(d) => d.debounce,
            Self::Throttle(t) => t.throttle,
        }
    }

    pub fn is_throttle(self) -> bool {
        matches!(self, Self::Throttle(_))
    }

    /// The change reaches the loom on the event itself. Not a wire default — it is what a node whose
    /// change is already discreet (a `select` option click) uses, so it never inherits the field's
    /// 250 ms debounce.
    pub const IMMEDIATE: Emit = Emit::Debounce(Debounce { debounce: 0 });
}

/// `{debounce: ms}` — the change reaches the loom once the field has been quiet that long, carrying the
/// last value. The right shape for a search box: the reader stops, the frame leaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct Debounce {
    pub debounce: u32,
}

/// `{throttle: ms}` — the first change goes at once and the rest coalesce to at most one per window,
/// the window's last value landing at its end. The right shape for a live preview that must keep
/// moving while the reader types, without a frame per letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct Throttle {
    pub throttle: u32,
}

fn submit_is_default(s: &SubmitSet) -> bool {
    s.modes() == [SubmitMode::Enter]
}

/// What a loom's fields become after it sends (ADR 0032 §4). One word, three exclusive values:
/// `keep` (absent — what a field always did), `clear` (the empty value of its own shape) and
/// `default` (the value `source.default` gave it at build time).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
#[derive(AccWire)]
pub enum ResetMode {
    #[default]
    Keep,
    Clear,
    Default,
}

fn reset_is_default(r: &ResetMode) -> bool {
    matches!(r, ResetMode::Keep)
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(any(feature = "ops", feature = "classify"), derive(ClassifyAttrs))]
#[derive(AccWire)]
pub struct LoomAttr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// When to send. Absent = `[enter]`.
    #[serde(default, skip_serializing_if = "submit_is_default")]
    pub submit: SubmitSet,
    /// Which modifier must be held with Enter for this loom's `enter` trigger to fire. Absent =
    /// plain Enter; set = modifier + Enter only, and plain Enter falls through (a multiline input
    /// inserts its native newline). Ignored when `submit` does not include `enter`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enter_modifier: Option<EnterModifier>,
    /// What the fields become after a send. Absent = `keep`.
    #[serde(default, skip_serializing_if = "reset_is_default")]
    pub reset: ResetMode,
    /// How many sends this loom has: absent or `-1` = unlimited, `0` = locked from the start. Each send
    /// takes one; at zero the loom's fields are disabled and it refuses to send (ADR 0032 §5).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sends: Option<i64>,
    /// Pull the keys of direct child looms into this loom's own scope (ADR 0072). One level only: a
    /// child loom that should flatten its own children says so itself. Keys pulled in must not
    /// collide with any other key in the scope.
    #[serde(default, skip_serializing_if = "is_false")]
    pub flatten: bool,
    /// Shaped-loom box (ADR 0115): draws the card edge and uniform padding (`boxed`, since `box`
    /// is a Rust keyword).
    #[serde(default, skip_serializing_if = "is_false", rename = "box")]
    pub boxed: bool,
    /// Lay the loom's children as a vertical stack instead of one row.
    #[serde(default, skip_serializing_if = "is_false")]
    pub stack: bool,
}

/// A loom packs a group of fields into one object and sends it (ADR 0032).
/// It owns the exit for its fields (`sink`), when they leave (`attrs.submit`), what they become
/// afterwards (`attrs.reset`) and how many times they may (`attrs.sends`) — the field itself owns
/// nothing but its value. `id` marks this submission (the instance), not the fields: fields are
/// named by their own `tag`. `attrs.flatten` pulls the keys of direct child looms into this
/// loom's own scope instead of keeping them nested under the child's `tag` (ADR 0072).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[derive(AccWire)]
pub struct Loom {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The key this loom contributes to its parent's packed object — the same `tag` rule a field follows,
    /// because a nested loom is an input of the enclosing one. Only read when the loom sits inside another
    /// loom; with no `tag` it packs nothing into its parent (`id` is identity, `dest` is where it sends, and
    /// neither is a name — ADR 0032 §4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<LoomAttr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dest: Option<DestMap>,
    /// An object slot whose values fill this loom's fields, one level at a time (ADR 0064): a field
    /// takes the value under its own `tag`, a nested loom takes the sub-object under its `tag`. It
    /// carries values, never structure — `children` stay the static shape they are. Absent = the
    /// fields keep their `source.default` and the loom writes nothing back to any slot.
    ///
    /// The slot is read from the value plane (`vals`), which the page writes with a `scope: local`
    /// sink; a record that arrives from a server comes as a node, not here (ADR 0066), so `scope` on
    /// this channel has no remote half.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotMap>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[acc(children)]
    pub children: Option<Vec<Accrete>>,
}

/// The preset animated icons a `glyph` node can draw. The artwork and motion live in
/// `ui_core::components::glyph` and `component.css`; the wire only names the preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
#[allow(non_camel_case_types)]
#[derive(AccWire)]
pub enum GlyphPreset {
    tool,
    workflow,
    search,
    #[default]
    thinking,
    streaming,
    document,
    code,
    database,
    voice,
    browser,
    image,
    inference,
    memory,
    done,
    retry,
    retry_warn,
    rate_limit,
    upload,
    download,
    cloud_sync,
    save,
    verify,
    send,
    export,
    reconnect,
    live,
    record_mic,
    record_video,
    notify,
    locate,
    delete,
    connect,
    boost,
    pairing,
    pay,
    bill,
    analytics,
    metrics,
    write,
    sort,
    archive,
    approve,
    delivery,
    deploy,
    security,
    alert,
    merge,
    container,
    key,
    swipe,
    maintenance,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(any(feature = "ops", feature = "classify"), derive(ClassifyAttrs))]
#[derive(AccWire)]
pub struct GlyphAttr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Preset icon; absent = `thinking`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset: Option<GlyphPreset>,
    /// CSS length for both sides; absent = `1em`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
}

/// A preset animated SVG glyph. See ADR 0109 (replacing ADR 0104's generated geometry).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[derive(AccWire)]
pub struct Glyph {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<GlyphAttr>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[derive(AccWire)]
pub struct Svg {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<SizeAttr>,
    /// ADR 0117 channel map: `value`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotMap>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[acc(children)]
    pub children: Option<Vec<Accrete>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[derive(AccWire)]
pub struct Path {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<ClassAttr>,
    /// ADR 0117 channel map: `value`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotMap>,
}

/// A chips display value (ADR 0115 §5): a string array shown as a segmented button group.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(any(feature = "ops", feature = "classify"), derive(ClassifyAttrs))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct ChipsAttr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Which array parts to show: -1 last item, 0 all items, 1 first item (default 0).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "chips_part"
    )]
    #[cfg_attr(feature = "schema", schemars(range(min = -1, max = 1)))]
    pub part: Option<i8>,
}

/// A string-array display value shown as a segmented button group (ADR 0115 §5). It is display
/// only: remove/add chrome belongs to the shaped loom's staging area, never to this node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[derive(AccWire)]
pub struct Chips {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<ChipsAttr>,
    /// ADR 0117 channel map: `value` (string or string array).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotMap>,
}

impl Chips {
    pub fn value_source(&self) -> Option<Source> {
        self.slot.as_ref().and_then(|m| m.to_source("value"))
    }

    /// Displayed part: -1 last, 0 all, 1 first; default 0.
    pub fn part(&self) -> i8 {
        self.attrs.as_ref().and_then(|a| a.part).unwrap_or(0)
    }
}

/// How much of the slot a `tiles` node puts on stage at once (ADR 0031 §4). Absent = every item is
/// laid out, the way the frame's CSS says; `{size: 1}` = one at a time, occupying the whole area —
/// the marquee, and also the page; `{size: N}` = a moving window of N consecutive items, which is
/// what a paged table needs (and what `rack.view.count` used to be). Nothing about the container
/// changes between the three: a window is a count, not a mode.
///
/// There is no default: a frame that says nothing has no window at all, and a window of zero would
/// be a box that can never show anything, so it is refused at decode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct Window {
    #[serde(deserialize_with = "size_at_least_one")]
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub size: usize,
}

/// A window narrower than one item is not a window: it would render an area that can never show
/// anything the frame asked for.
fn chips_part<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<i8>, D::Error> {
    use serde::de::Error;
    let value = Option::<i8>::deserialize(d)?;
    if let Some(part) = value
        && !(-1..=1).contains(&part)
    {
        return Err(D::Error::custom("chips part must be -1, 0 or 1"));
    }
    Ok(value)
}

fn size_at_least_one<'de, D: serde::Deserializer<'de>>(d: D) -> Result<usize, D::Error> {
    use serde::de::Error;
    match usize::deserialize(d)? {
        0 => Err(D::Error::custom(
            "window size is at least 1; a zero-width window shows nothing",
        )),
        n => Ok(n),
    }
}

/// What advances the stage (ADR 0031 §4). Exactly two answers, because there are exactly two ways
/// an item gets there: a clock this node owns, or a slot the world writes. Omitted = no stepping.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(untagged, deny_unknown_fields)]
#[derive(AccWire)]
pub enum Step {
    /// `{timer: 4000}` — ms between turns. One clock per node, stopped when the node goes away:
    /// rotation, dwell and "newest on top" are all this.
    Timer { timer: u64 },
    /// `{slot: "page"}` — the value of that slot says which item is on stage. What a `pages` node
    /// was: a selection driven from outside (a nav click, a route, another component).
    Slot { slot: String },
}

/// The direction a `tiles`' ITEMS flow in (ADR 0035) — flex's meaning, not "the shape of an entry":
/// `row` lays the items out left to right, `row-reverse` right to left, `col` top to bottom,
/// `col-reverse` bottom to top.
///
/// The words are flex's because a frame author already knows them, down to the `-reverse` spellings
/// that reverse the ORDER without changing the axis. The default is `col`, the one place this
/// vocabulary deliberately differs from flex: flex lays out inline content and starts on a line,
/// while `tiles` lays out a list of items — and an unlabelled list is vertical.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[derive(AccWire)]
pub enum Dir {
    Row,
    RowReverse,
    #[default]
    Col,
    ColReverse,
}

/// Geometry overflow: what the items do when they no longer fit (ADR 0098, ADR 0099).
///
/// `wrap` is adjacent cross-axis expansion; `wrap-reverse` mirrors the lines; `grow` keeps one
/// line and lets the area grow along the main axis (clipping/scrolling is the host's or a CSS
/// trait's job); `stack` switches the axis when the tile is narrower than the CSS breakpoint
/// (row/row-reverse items become a stack). Absent defaults to `grow` for both shapes; only a 1D
/// list accepts anything else, and a 2D grid accepts only `grow`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[derive(AccWire)]
pub enum Overflow {
    #[default]
    Wrap,
    WrapReverse,
    Grow,
    Stack,
}

/// One container for a slot's items, cut into blocks (ADR 0031 §4): `rack` and `pages` were this
/// node with different steppers. `children` are the default items; `items` are the row templates
/// (a nested `{type: tiles}` is the hole; no hole appends the row after the template's children).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[derive(AccWire)]
pub struct Tiles {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<TilesAttr>,
    /// ADR 0117 channel maps: `value` (old source) and `view` (old attrs.view).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotMap>,
    /// ADR 0117 uplink map: `value` (old sink for tree gestures).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dest: Option<DestMap>,
    /// The default items, one node per item: the list while the source's slot has never been
    /// written (ADR 0067 — one owner).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[acc(children)]
    pub children: Option<Vec<Accrete>>,
    /// Row templates, called roles (ADR 0115), one template per `role`, plus one
    /// default for rows that match none (ADR 0020, revised by ADR 0090). A template is a node tree with an optional hole
    /// (`{type: tiles}`); without a hole the row is appended after the template's own children.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roles: Option<Vec<Accrete>>,
}

impl Tiles {
    pub fn value_source(&self) -> Option<Source> {
        self.slot.as_ref().and_then(|m| m.to_source("value"))
    }

    pub fn value_sink(&self) -> Option<Sink> {
        self.dest.as_ref().and_then(|m| m.to_sink("value"))
    }

    /// `slot.view` keeps the old local default scope when the binding does not spell `scope`.
    pub fn view_source(&self) -> Option<TileViewSource> {
        let slot = self.slot.as_ref()?;
        let Some(bind) = slot.bind("view") else { return None };
        Some(TileViewSource {
            slot: bind.name,
            scope: bind.scope.unwrap_or(Scope::Local),
            path: bind.path,
            default: bind.default,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(any(feature = "ops", feature = "classify"), derive(ClassifyAttrs))]
#[derive(AccWire)]
pub struct TilesAttr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Which way the ITEMS flow (ADR 0035), in flex's sense. `row` is a strip: items left to right,
    /// and each entry's fields run down it, in the grid's ROW axis. `col` (default) is a list: items
    /// top to bottom, each entry's fields across it, in the grid's COLUMN axis — the table every
    /// frame already draws. `row-reverse` / `col-reverse` keep the shape and reverse the order the
    /// items arrive in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dir: Option<Dir>,
    /// Geometry overflow (ADR 0099): `wrap` / `wrap-reverse` / `grow` / `stack`. Absent defaults
    /// to `grow`. See [`Overflow`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overflow: Option<Overflow>,
    /// Absent = every item is laid out and nothing steers; present = that many consecutive items
    /// are on stage at once, starting at the cursor (ADR 0031 §4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<Window>,
    /// What advances the window. Only meaningful with a `window`: a stepper with nothing to step is
    /// a frame error at load, not a clock that ticks for nobody.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<Step>,
    /// Absent = each item is a node drawn as it is, one block per item. Present = each item is an
    /// ENTRY and each field projects one of its children into a cell (ADR 0031 §4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fields: Option<Vec<Field>>,
    /// Absent = no header row. The cells carry `role`, so the frame styles its own header.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<Header>,
    /// Which straight rules the grid draws (ADR 0094). Absent or empty = no rules. Any subset of
    /// `outer-horizontal` / `outer-vertical` / `inner-horizontal` / `inner-vertical`, read in
    /// physical screen orientation; the order is not significant. Only meaningful with `fields`
    /// (the two-dimensional mode); on a one-dimensional list it draws nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rules: Option<Vec<Rule>>,
    /// A `d1`-only parameter of the cross-axis `wrap` (ADR 0096, revised by ADR 0099): equal
    /// columns that fill the row (`repeat(auto-fill, minmax(min(<value>, 100%), 1fr))`). It stays a
    /// one-dimensional list (`d1`); `fields` is a different data shape and wins by being refused
    /// with this field at load. Valid only with `overflow: wrap` and `dir` absent/`row`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_column: Option<String>,
    /// Automatic tail-follow policy (ADR 0098, ADR 0099). Absent means `true`; explicit `false`
    /// turns it off. It applies only when there is no `window` and the element is a scrolling
    /// viewport; it is not tied to overflow geometry.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub follow: Option<bool>,
    /// Where the built-in window indicator sits (ADR 0100): `top` / `bottom` / `left` / `right`.
    /// Absent = `bottom` whenever `window` is present; an explicit value without `window` is
    /// refused at load. It is a state display, not an input — control stays `step` / timer / slot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indicator: Option<Indicator>,
    /// Opt in to the tree mode (ADR 0115): rows nest by their path ids (`a/b`), with twisty
    /// expansion, guides, checks and optional drag/delete gestures. Absent/false = the ordinary
    /// list/grid.
    #[serde(default, skip_serializing_if = "is_false")]
    pub tree: bool,
    /// Tree mode: one level of indent; a CSS length, `1rem` when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indent: Option<String>,
    /// Tree mode: draw one guide line per level across the indent; `true` when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guides: Option<bool>,
    /// Tree mode: rows may be dragged onto another row (re-parent) or onto the background (root).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draggable: Option<bool>,
    /// Tree mode: draw a delete control per row; a click emits `{op: "delete", path}`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deletable: Option<bool>,
    /// Tree mode: a JSON Pointer into a row node's wire shape; three-valued selection on parents.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
    /// Tree mode: initial closed paths; expansion is browser state and never goes on the wire.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collapsed: Option<Vec<String>>,
}

/// A view-state binding for `tiles.attrs.view` (ADR 0108). Same wire shape as `Source`, except
/// that an omitted scope means `local` (view state belongs to the page by default).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct TileViewSource {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    #[serde(default = "view_local_scope", skip_serializing_if = "scope_is_local")]
    pub scope: Scope,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<serde_json::Value>"))]
    pub path: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<serde_json::Value>"))]
    pub default: Option<Value>,
}

impl Default for TileViewSource {
    fn default() -> Self {
        Self {
            slot: None,
            scope: Scope::Local,
            path: None,
            default: None,
        }
    }
}

fn view_local_scope() -> Scope {
    Scope::Local
}

fn scope_is_local(scope: &Scope) -> bool {
    *scope == Scope::Local
}

impl TileViewSource {
    /// Read the binding through the same channel vocabulary as any other `Source`.
    pub fn as_source(&self) -> Source {
        Source {
            slot: self.slot.clone(),
            scope: self.scope,
            path: self.path.clone(),
            default: self.default.clone(),
        }
    }
}

/// The query state carried by `tiles.attrs.view` (ADR 0108): stable multi-key sort, one closed
/// filter predicate, and paging applied after filter and sort. `page_size: 0` means all rows and
/// an out-of-range page clamps to the last page. The wire vocabulary matches FoF's table view.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct TileView {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sort: Vec<TileSortKey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<TilePredicate>,
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub page: usize,
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub page_size: usize,
}

fn is_zero_usize(value: &usize) -> bool {
    *value == 0
}

/// One sort key for a `tiles` query; `field` names a `fields[].key` in 2D mode or a role /
/// data-path expression in either mode (ADR 0108).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct TileSortKey {
    pub field: String,
    #[serde(default)]
    pub order: TileOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
#[derive(AccWire)]
pub enum TileOrder {
    #[default]
    Asc,
    Desc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
#[derive(AccWire)]
pub enum TileCompare {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

/// One row predicate for a `tiles` query. This is the same closed vocabulary as FoF's table
/// predicate (ADR 0108): compare, boolean composition, null tests, `in`, anchored wildcard
/// `like` and inclusive numeric `between`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(tag = "op", rename_all = "snake_case")]
#[derive(AccWire)]
pub enum TilePredicate {
    Compare {
        field: String,
        cmp: TileCompare,
        #[cfg_attr(feature = "schema", schemars(with = "serde_json::Value"))]
        value: Value,
    },
    And {
        clauses: Vec<TilePredicate>,
    },
    Or {
        clauses: Vec<TilePredicate>,
    },
    Not {
        clause: Box<TilePredicate>,
    },
    IsNull {
        field: String,
    },
    NotNull {
        field: String,
    },
    In {
        field: String,
        #[cfg_attr(feature = "schema", schemars(with = "Vec<serde_json::Value>"))]
        values: Vec<Value>,
    },
    Like {
        field: String,
        pattern: String,
        #[serde(default, skip_serializing_if = "is_false")]
        ignore_case: bool,
    },
    Between {
        field: String,
        low: f64,
        high: f64,
    },
}

/// Where a windowed `tiles` paints its built-in pager bars (ADR 0100). Only meaningful when
/// `window` is present; absent defaults to `bottom` in the renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
#[derive(AccWire)]
pub enum Indicator {
    Top,
    #[default]
    Bottom,
    Left,
    Right,
}

/// One straight rule a two-dimensional `tiles` draws (ADR 0094). The four words name the four
/// independent places a table has — an outer edge and an inner separator on each axis:
/// `outer-horizontal` is the top and bottom edge, `outer-vertical` the left and right edge,
/// `inner-horizontal` the boundary between adjacent rows, `inner-vertical` the boundary between
/// adjacent fields. They describe what the reader sees, not the model's axes: under `dir: row*`
/// the table is transposed, so horizontal rules separate field rows and vertical rules separate
/// entry columns. The four words combine freely (any subset, sixteen combinations).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[derive(AccWire)]
pub enum Rule {
    OuterHorizontal,
    OuterVertical,
    InnerHorizontal,
    InnerVertical,
}

/// The render-side view of a tree-mode `tiles` (ADR 0115). No longer a wire node: `tiles_`
/// builds this from the tiles node and hands it to the tree renderer. Rows are the items; a row's
/// `id` is its path (`a/b`), and nesting is the path prefix — the list order is the sibling
/// order. The tree owns no copy of the data: each structural gesture leaves on its own `dest`
/// key (`move`, `delete`, `check`) with its arguments only — no `op` inside the payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[cfg_attr(feature = "ops", ui_acrete(default_col = "true"))]
pub struct TreeView {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<TreeViewAttr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotMap>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dest: Option<DestMap>,
    /// The default roots: a row's `id` is its path (`a/b`), so a static tree is written as the tree
    /// it is. The tree while the source's slot has never been written (ADR 0067).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<Accrete>>,
    /// Row templates, one per `role` plus a default (ADR 0020).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roles: Option<Vec<Accrete>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(any(feature = "ops", feature = "classify"), derive(ClassifyAttrs))]
pub struct TreeViewAttr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<String>>,
    /// Which row template draws a row; absent falls back to the untagged template.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// One level of indent; a CSS length, `1rem` when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indent: Option<String>,
    /// Draw one guide line per level across the indent; `true` when absent (the IDE file-tree look).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guides: Option<bool>,
    /// Rows may be dragged onto another row (re-parent) or onto the background (root).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draggable: Option<bool>,
    /// Draw a delete control per row; a click emits `{op: "delete", path}`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deletable: Option<bool>,
    /// A JSON Pointer into a row node's wire shape: a leaf's box reads it. A row with children
    /// shows the fold of its descendants instead (ADR 0063, three-valued selection). Absent = no
    /// box at all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
    /// Initial closed paths; expansion is browser state and never goes on the wire.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collapsed: Option<Vec<String>>,
}

/// A tag's attrs: the displayed path capsule and the lazy option menu it opens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(any(feature = "ops", feature = "classify"), derive(ClassifyAttrs))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct TagAttr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Text shown when the path is empty (default `＋`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    /// Show only the leaf name in the capsule instead of the whole path (default false).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leaf_only: Option<bool>,
    /// Draw the clear/delete control when a path is set (default true).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clearable: Option<bool>,
}

/// A path-valued tag (ADR 0111): the value is a path of `(id, name)` pairs, the menu is fed by the
/// producer through the `options` slot, and add/delete gestures leave through `sink`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
#[cfg_attr(feature = "ops", ui_acrete(default_col = "false"))]
pub struct Tag {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<TagAttr>,
    /// ADR 0117 channel maps: `value` (current path), `options` (producer-written menu).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotMap>,
    /// ADR 0117 uplink map: `value` (old sink for add/delete gestures).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dest: Option<DestMap>,
}

impl Tag {
    pub fn value_source(&self) -> Option<Source> {
        self.slot.as_ref().and_then(|m| m.to_source("value"))
    }

    pub fn options_source(&self) -> Option<Source> {
        self.slot.as_ref().and_then(|m| m.to_source("options"))
    }

    pub fn value_sink(&self) -> Option<Sink> {
        self.dest.as_ref().and_then(|m| m.to_sink("value"))
    }
}

/// Attrs for the native FoF `chart` component: class and role only. No inline style and no
/// opaque module options; chart styling comes from the payload/style tokens, and the FoF table
/// view is a fluxen `tiles` concern (ADR 0108 / 0112).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(any(feature = "ops", feature = "classify"), derive(ClassifyAttrs))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct ChartAttr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
}

/// Native FoF chart (ADR 0112): fluxen owns the component and FoF core state; data is a `payload`
/// slot carrying `{spec, data?, state?, style?}`, `updates` is the list slot of FoF deltas, and
/// `sink` receives interaction events.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
#[cfg_attr(feature = "ops", ui_acrete(default_col = "false"))]
pub struct Chart {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<ChartAttr>,
    /// ADR 0117 channel maps: `data` (initial snapshot) and `updates` (delta rows).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotMap>,
    /// ADR 0117 uplink map: `value` (old sink for chart gestures).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dest: Option<DestMap>,
}

impl Chart {
    pub fn data_source(&self) -> Option<Source> {
        self.slot.as_ref().and_then(|m| m.to_source("data"))
    }
    pub fn updates_source(&self) -> Option<Source> {
        self.slot.as_ref().and_then(|m| m.to_source("updates"))
    }
}

/// One field of a grid (ADR 0031 §4). `key` names the entry field this field projects — the
/// `attrs.role` of one of the entry's children — and it is also what a two-row header derives
/// its group from: split on `/`, everything before the last one is the group and the rest is the leaf
/// (`price/retail` sits under `price`). Formatting has no spelling yet, so it is not implemented.
///
/// A FIELD, not a column: `column` names where a thing sits, and where it sits is `dir`'s business.
/// `tiles` has a direction of its own (`row | row-reverse | col | col-reverse`, ADR 0035), and the
/// fields run across it with `dir: col` and down it with `dir: row` — so a word that names one of
/// the two would be a lie half the time. `field` names the thing itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[derive(AccWire)]
pub struct Field {
    pub key: String,
    /// The header text; absent falls back to the key's leaf.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// A CSS track size (`12rem`, `minmax(0, 2fr)`); absent is `minmax(0, 1fr)`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<String>,
    /// Where the field's content sits horizontally inside its cell (ADR 0094): inside the cell
    /// box, which always fills the field's track. Absent = `start`. Header leaf cells follow it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<Align>,
    /// Extra class tokens for this field's cells: a field is not an element, so it is addressed
    /// the way the rest of the renderer addresses things (ADR 0031 §4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selectors: Option<Vec<String>>,
    /// Where the field's content sits vertically inside its cell (ADR 0094). Absent = `center`,
    /// which is what a row already did. Header leaf cells follow it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valign: Option<Align>,
}

/// Where a cell's content sits inside its field (ADR 0094): `align` horizontally, `valign`
/// vertically. `start` is what a text cell already does horizontally and `center` is what a row
/// already does vertically; both defaults stay off the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
#[derive(AccWire)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

/// Which side of the field axis the header sits on (ADR 0099): `start` is the default (above for
/// `dir: col*`, left for `dir: row*`). This replaces `wrap-reverse`'s old header-side side effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
#[derive(AccWire)]
pub enum HeaderSide {
    #[default]
    Start,
    End,
}

/// The header of a grid (ADR 0031 §4, ADR 0035): the cells carry `role` — one hook for the whole
/// header, since no header cell is a special element. `layers: 2` puts a group layer over a leaf
/// layer, both read off the fields' keys; there is no second shape to say the same thing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[derive(AccWire)]
pub struct Header {
    pub role: String,
    /// `1` (default) or `2`: how many LINES of header cells there are along the field axis. A
    /// direction word (`rows`) named where the header sat, which stopped being true the moment
    /// `dir: row` made the header a column; a layer is one line whatever axis it runs on.
    #[serde(
        default = "layers_default",
        skip_serializing_if = "layers_is_one",
        deserialize_with = "layers_1_or_2"
    )]
    #[cfg_attr(feature = "schema", schemars(range(min = 1, max = 2)))]
    pub layers: u8,
    /// Where the header sits on the field axis (ADR 0099): absent = start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<HeaderSide>,
}

/// Absent `layers` is one layer, not zero: `default` alone would hand back `0` and the node would
/// claim a header with no cells.
fn layers_default() -> u8 {
    1
}

fn layers_is_one(layers: &u8) -> bool {
    *layers <= 1
}

/// `layers` is a closed set of two answers (ADR 0031 §4). A third value would otherwise render as
/// something nobody chose, so it is refused where every other shape is checked: at decode.
fn layers_1_or_2<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    use serde::de::Error;
    match u8::deserialize(d)? {
        n @ (1 | 2) => Ok(n),
        other => Err(D::Error::custom(format!(
            "header layers is 1 or 2; got {other}"
        ))),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(any(feature = "ops", feature = "classify"), derive(ClassifyAttrs))]
#[derive(AccWire)]
pub struct ButtonAttr {
    #[serde(default)]
    pub oneshot: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[derive(AccWire)]
pub struct Button {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<ButtonAttr>,
    /// ADR 0117 channel map: `value`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotMap>,
    /// The button's label content, composed as nodes; `source` is the string fallback when absent
    /// (ADR 0077).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[acc(children)]
    pub children: Option<Vec<Accrete>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(any(feature = "ops", feature = "classify"), derive(ClassifyAttrs))]
#[derive(AccWire)]
pub struct LinkAttr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// The address, written as `<a href>`. A path (`/chat`) is followed by the host runtime as a
    /// page turn without a reload; anything else is left to the browser. The same value lets the
    /// runtime mark the link whose path is the page now showing (`aria-current="page"`).
    pub href: String,
}

/// A link: text that navigates (an `<a href>`), not a submit control. Contrast `button`, which
/// carries no exit of its own and submits the enclosing loom; a link carries its destination and
/// needs no loom. Its label rides `source` like any text node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[derive(AccWire)]
pub struct Link {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<LinkAttr>,
    /// ADR 0117 channel map: `value`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotMap>,
    /// The link's label content, composed as nodes; `source` is the string fallback when absent
    /// (ADR 0077).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[acc(children)]
    pub children: Option<Vec<Accrete>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(any(feature = "ops", feature = "classify"), derive(ClassifyAttrs))]
#[derive(AccWire)]
pub struct ImageAttr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desc: Option<String>,
    #[serde(default)]
    pub thumb: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[derive(AccWire)]
pub struct Image {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<ImageAttr>,
    /// ADR 0117 channel map: `value`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotMap>,
}

/// Static configuration of an `input` (ADR 0117): class/role plus field kind, layout and timing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(any(feature = "ops", feature = "classify"), derive(ClassifyAttrs))]
#[derive(AccWire)]
pub struct InputAttr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub horizontal: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<InputKind>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub multiline: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub newline: Option<EnterModifier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emit: Option<Emit>,
}

/// A field: one value, one line (or many, with `multiline`) (ADR 0032).
///
/// Unknown keys are refused: a field has no `sink` any more, and an old page that still carries one should
/// hear about it rather than quietly lose the write.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct Input {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The field's name inside an enclosing loom: the loom packs this tag
    /// as the key, so the sink's address no longer names the field.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<InputAttr>,
    /// ADR 0117 channel maps: `value` (old source) and `placeholder`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotMap>,
    /// The field's internal layout template (ADR 0082, revised 2026-12-23): layout content, not
    /// the value. A nested `input` node is the hole where the real editable control is placed
    /// (a position token; its own field properties are ignored, and its `attrs.class` lands on
    /// the control's root). No hole = children draw before the editable element (implicit
    /// trailing hole); more than one hole is an error and draws nothing. Content, not the value:
    /// `source`/`tag` still own the value and children take no part in packing or reset. A tag
    /// list that arrives at runtime is a slot-bound `tiles` or `frame` child.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[acc(children)]
    pub children: Option<Vec<Accrete>>,
}

impl Input {
    pub fn kind(&self) -> Option<&InputKind> {
        self.attrs.as_ref().and_then(|a| a.kind.as_ref())
    }

    pub fn multiline(&self) -> bool {
        self.attrs.as_ref().is_some_and(|a| a.multiline)
    }

    pub fn newline(&self) -> Option<EnterModifier> {
        self.attrs.as_ref().and_then(|a| a.newline)
    }

    /// The field's timing, with the default filled in — the renderer's entry point.
    pub fn emission(&self) -> Emit {
        self.attrs.as_ref().and_then(|a| a.emit).unwrap_or_default()
    }

    pub fn placeholder_source(&self) -> Option<Source> {
        self.slot.as_ref().and_then(|m| m.to_source("placeholder"))
    }
}

/// Static configuration of an `upload` (ADR 0117): class/role plus accept and multiple.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(any(feature = "ops", feature = "classify"), derive(ClassifyAttrs))]
#[derive(AccWire)]
pub struct UploadAttr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub horizontal: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accept: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub multiple: bool,
}

/// An upload field: a tagged field whose value is a file reference (ADR 0074). Like any field it
/// has no exit of its own — the enclosing loom packs its value and owns `submit`/`reset`/`sends`.
/// The bytes never touch the wire: the host's upload hook carries them, the field holds the
/// result `{name, size?, type?, value?}` (one record, or a list with `multiple`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct Upload {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The field's name inside an enclosing loom (same rule as an input's `tag`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<UploadAttr>,
    /// ADR 0117 channel maps: `value` (record/list + prefill) and `placeholder` (button label).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotMap>,
    /// The choose button's label content, composed as nodes; `placeholder` is the string fallback
    /// when absent (ADR 0077).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[acc(children)]
    pub children: Option<Vec<Accrete>>,
}

impl Upload {
    pub fn accept(&self) -> Option<&str> {
        self.attrs.as_ref().and_then(|a| a.accept.as_deref())
    }

    pub fn multiple(&self) -> bool {
        self.attrs.as_ref().is_some_and(|a| a.multiple)
    }

    pub fn placeholder_source(&self) -> Option<Source> {
        self.slot.as_ref().and_then(|m| m.to_source("placeholder"))
    }
}

/// The shapes a `select` can take, all optional and all defaulting to the plain inline list (ADR 0049).
/// ADR 0075 adds `pill`: the menu drawn as one horizontal capsule with a sliding thumb — a shape of
/// the menu, not a second menu kind.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(any(feature = "ops", feature = "classify"), derive(ClassifyAttrs))]
#[derive(AccWire)]
pub struct PickerAttr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<PickerKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emit: Option<Emit>,
    /// Whether the options fold away behind the current choice (`true`) or stand in the page as they are
    /// (the default). Open and closed is the renderer's own state — it never travels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expand: Option<bool>,
    /// Which way the options run: `row` is a row of buttons, `col` (the default) a list. It lays out both
    /// the standing form and what a fold opens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dir: Option<Dir>,
    /// Whether more than one option may be chosen. A single choice is one key; several are a list of them,
    /// which is what the field then packs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multiple: Option<bool>,
    /// The menu as one horizontal capsule with a sliding thumb (`true`; ADR 0075). Single-choice,
    /// always open: conflicts with `multiple` and `expand`, and with a column `dir` — refused at load.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pill: Option<bool>,
    /// Where the folded menu opens relative to the trigger (ADR 0097): `{h: left, v: bottom}` is
    /// below and start-aligned (the default); `{h: left, v: top}` opens above.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direction: Option<Spot>,
    /// Live-option prefetch depth (ADR 0116): `load` asks request this many levels below the
    /// branch path; `0` disables hover/focus prefetch (expand-only). Absent = 2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefetch: Option<u8>,
}

/// A picker (ADR 0031 §2): the field you cannot type into — a menu of option rows, one of which is the
/// current choice. ADR 0049 adds the three shapes in `PickerAttr` (folded, a direction, several choices)
/// without a second node, and ADR 0050 adds `kind`: the same node is also the slider and the switch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
#[cfg_attr(feature = "ops", ui_acrete(default_col = "true"))]
pub struct Picker {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The field's name inside an enclosing loom (same rule as `input`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<PickerAttr>,
    /// ADR 0117 channel maps: `value` (old source) and `options` (candidate rows).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotMap>,
    /// ADR 0117 uplink event map (query/load/pick reserved for ADR 0116).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dest: Option<DestMap>,

    /// Default option rows, the same shape as `tiles.children` (ADR 0115): shown while the
    /// `options` list slot has never been written; once it is written the slot's rows win
    /// (one owner, ADR 0067). Not the field's value (`source`) and not its templates (`roles`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[acc(children)]
    pub children: Option<Vec<Accrete>>,
    /// Row templates for menu rows (ADR 0090), called roles (ADR 0115): a template per role,
    /// plus one default. A template is a node tree with an optional hole (`{type: picker}`); no
    /// hole appends the row after the template's own children. Applies to menu rows only, not the
    /// folded face or `pill` segments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roles: Option<Vec<Accrete>>,
}

impl Picker {
    pub fn kind(&self) -> Option<&PickerKind> {
        self.attrs.as_ref().and_then(|a| a.kind.as_ref())
    }

    pub fn emission(&self) -> Emit {
        self.attrs.as_ref().and_then(|a| a.emit).unwrap_or_default()
    }

    pub fn prefetch(&self) -> u8 {
        self.attrs.as_ref().and_then(|a| a.prefetch).unwrap_or(2)
    }

    pub fn query_sink(&self) -> Option<Sink> {
        self.dest.as_ref().and_then(|m| m.to_sink("query"))
    }

    pub fn load_sink(&self) -> Option<Sink> {
        self.dest.as_ref().and_then(|m| m.to_sink("load"))
    }

    pub fn pick_sink(&self) -> Option<Sink> {
        self.dest.as_ref().and_then(|m| m.to_sink("pick"))
    }

    /// The field's value channel (`slot.value`), in the old `Source` view renderer hooks use.
    pub fn value_source(&self) -> Option<Source> {
        self.slot.as_ref().and_then(|m| m.to_source("value"))
    }

    /// The candidate rows channel (`slot.options`).
    pub fn options_source(&self) -> Option<Source> {
        self.slot.as_ref().and_then(|m| m.to_source("options"))
    }
}

/// An entry: a group of named data fields, as one item of a list — each field a child node whose
/// `attrs.role` is the field's name (ADR 0031 §4 — an entry is the item of a `tiles` that has
/// `fields`).
///
/// A field whose direct children are themselves entries holds a LIST of entries, which a grid draws
/// as child rows under the row it belongs to. That is the whole of "hierarchy instead of spans": the
/// data already says which row a row belongs to, so the markup does not merge cells to say it again.
///
/// An ENTRY, not a record: `record` implies a row, and a row is a direction word. `tiles` runs its
/// items along whichever axis `dir` names (`row | row-reverse | col | col-reverse`), and on the
/// horizontal one the items flow across a row — where "record" (a row's worth) would name the
/// container, not the thing. `entry` names the thing itself: what a list holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[derive(AccWire)]
#[cfg_attr(feature = "ops", ui_acrete(default_col = "true"))]
pub struct Entry {
    /// The item's key (ADR 0031 §4, "Every item has a key"): an entry that names itself keeps that
    /// name across removals and re-sorts; one that does not is addressed by where it arrived.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<ClassAttr>,
    /// The fields. A child's `attrs.role` is the field's name, so a field projects by that
    /// key rather than by position — reordering fields cannot move a value to another field.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[acc(children)]
    pub children: Option<Vec<Accrete>>,
}

/// The six typing-cursor presets for `TextAttr.tail` (icons2). The markup and motion live in
/// `ui_core::widgets::text` and `component.css`; the wire only names the preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
#[allow(non_camel_case_types)]
#[derive(AccWire)]
pub enum TextTailPreset {
    dot,
    bar,
    sparkle,
    ring,
    block,
    dots,
}

impl TextTailPreset {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::dot => "dot",
            Self::bar => "bar",
            Self::sparkle => "sparkle",
            Self::ring => "ring",
            Self::block => "block",
            Self::dots => "dots",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(any(feature = "ops", feature = "classify"), derive(ClassifyAttrs))]
#[derive(AccWire)]
pub struct TextAttr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Typing-cursor preset while text changes (`dot`, `bar`, `sparkle`, `ring`, `block`, `dots`);
    /// omitted when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tail: Option<TextTailPreset>,
    /// Report streaming liveness (`live beat-a|beat-b`) on changes without drawing a tail glyph;
    /// used when a sibling component (a `glyph`) shows the moving indicator. Absent = false.
    #[serde(default, skip_serializing_if = "is_false")]
    pub live: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[derive(AccWire)]
#[cfg_attr(feature = "ops", ui_acrete(default_col = "true"))]
pub struct Text {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<TextAttr>,
    /// ADR 0117 channel map: `value`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotMap>,
}

/// A frame is a box: it wraps children, it can read a slot, and (ADR 0034) it is the
/// only thing that can carry cargo — as a source (`draggable`), as a landing
/// (`accept` + `sink`), or as both.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(any(feature = "ops", feature = "classify"), derive(ClassifyAttrs))]
#[derive(AccWire)]
pub struct FrameAttr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub horizontal: Option<bool>,
    #[allow(non_camel_case_types)]
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<serde_json::Value>"))]
    pub grid: Option<Value>,
    /// Inline style, written as it is. This is the surface `group` had: a frame can
    /// say everything a `group` could.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<HashMap<String, String>>,
    /// This box may be dragged away (ADR 0034). Its cargo is its own subtree — there
    /// is no second payload to keep in step with it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draggable: Option<Draggable>,
    /// What cargo this box takes (ADR 0034). Absent `tag` = takes any. Needs `sink`:
    /// a drop that cannot emit is a frame error at load.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accept: Option<Accept>,
    /// Where the body sits (ADR 0089). Absent = `inline`.
    #[serde(default, skip_serializing_if = "is_default_place")]
    pub place: Place,
    /// Where the body sits relative to the head (`place: anchor`) or which edge it hugs
    /// (`place: viewport`, the drawer). Absent = `{h: left, v: bottom}` for anchor and
    /// `{h: left, v: center}` for a drawer (ADR 0097).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direction: Option<Spot>,
    /// A click outside the body closes an overlay. Absent = true for an anchor and a drawer, false
    /// for a bound modal (which closes by clearing its slot).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dismiss: Option<bool>,
    /// `viewport` only: the body's width. Absent = whatever the class says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<String>,
    /// `viewport` only: where on the page it sits (`right: 1rem, top: 1rem`, …).
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub pos: Option<PositionAttr>,
    /// Static visibility: `true`/`false` or `{toggle: initial}` (ADR 0117). A bound open state
    /// lives in `slot.open`, not here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<OpenAttr>,
    /// `inline` only: where the head sits on the body border (`{h: left, v: top}` = top-left
    /// corner). Absent = the head stays in normal flow before the body (ADR 0097).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head_pos: Option<Spot>,
    /// An edge the user may drag to resize this box locally (ADR 0113). Absent = fixed size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resize: Option<FrameResize>,
}

/// Which edge of a frame is draggable (ADR 0113). The edge picks the axis too: top/bottom resize
/// height, left/right resize width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
#[derive(AccWire)]
pub enum ResizeEdge {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

impl ResizeEdge {
    pub fn vertical(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

/// Browser-local frame resizing (ADR 0113): dragging the named edge changes the box's own
/// width/height; no server round-trip. `min`/`max` are CSS pixels; absent means 24px / unbounded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct FrameResize {
    #[serde(default)]
    pub edge: ResizeEdge,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
}

/// The tag of a draggable box's cargo (ADR 0034). Absent = untagged: a target that
/// names no tag takes it, a target that names one does not.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct Draggable {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
}

/// Which cargo a box takes (ADR 0034): absent `tag` = any, a tag = that one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
#[derive(AccWire)]
pub struct Accept {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[derive(AccWire)]
#[cfg_attr(feature = "ops", ui_acrete(default_col = "true"))]
pub struct Frame {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<FrameAttr>,
    /// ADR 0117 channel map: `value` (old source for body list slot).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotMap>,
    /// ADR 0117 uplink map: `value` (old sink for drop gestures).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dest: Option<DestMap>,
    /// The always-visible head (ADR 0089): a summary line, a trigger, or a field label. Optional;
    /// the body is `children`/`source`. The head is never replaced by `source` and stays visible
    /// while `open` hides the body.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head: Option<Box<Accrete>>,
    /// The default content: the boxes drawn while the bound list slot holds nothing (ADR 0067 —
    /// one owner). A frame filled by the world is written empty here and gets every row as an
    /// action; a static frame pushes nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[acc(children)]
    pub children: Option<Vec<Accrete>>,
}

impl Frame {
    pub fn open_source(&self) -> Option<Source> {
        self.slot.as_ref().and_then(|m| m.to_source("open"))
    }

    /// Combined visibility state: `slot.open` (Bound) wins over static attrs.open.
    pub fn open_state(&self) -> Option<Open> {
        if let Some(src) = self.open_source() {
            return Some(Open::Bound(src));
        }
        Some(match self.attrs.as_ref()?.open.as_ref()? {
            OpenAttr::Fixed(v) => Open::Fixed(*v),
            OpenAttr::Toggle(t) => Open::Toggle(*t),
        })
    }
}

/// A registered template, instantiated by name (ADR 0006). Renamed from `Template`
/// (ADR 0034); the definition side is unchanged.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyAccrete))]
#[derive(AccWire)]
pub struct Stamp {
    name: String,
    #[cfg_attr(
        feature = "schema",
        schemars(with = "serde_json::Map<String, serde_json::Value>")
    )]
    data: Value,
}

#[allow(non_camel_case_types)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "ops", derive(AccreteOps))]
#[cfg_attr(feature = "classify", derive(ClassifyVariant))]
#[serde(tag = "type")]
#[derive(AccWire)]
#[acc(packed)]
// Frame (608 B) and Picker (400 B) are the fixed payload structs; boxing them would ripple
// through the derived AccWire/AccreteOps shapes and every pattern match for a marginal gain.
#[allow(clippy::large_enum_variant)]
pub enum Accrete {
    /// A box (ADR 0027/0034). It reads a slot and it is the only place cargo lives:
    /// `attrs.draggable` makes it a drag source, `attrs.accept` + `sink` a landing.
    /// It takes a fallback id because a landing emits, and the frame's id is the id
    /// of what was dropped on.
    #[ui_acrete(has_id = "true")]
    frame(Frame),
    #[ui_acrete(has_id = "true")]
    addon(Addon),
    /// A data-only envelope read by an `Addon`; it renders no DOM.
    #[ui_acrete(skip = "true")]
    payload(Payload),
    loom(Loom),
    svg(Svg),
    path(Path),
    /// One container for a slot's items (ADR 0031 §4): `window` says how many are on it, `step`
    /// what advances it. `rack` and `pages` were the same node with different steppers.
    #[ui_acrete(has_id = "true")]
    tiles(Tiles),
    /// An entry — the item a `tiles` with `fields` projects (ADR 0031 §4). Rendered on its own it
    /// is a block of its fields; the grid is what turns it into a row.
    entry(Entry),
    button(Button),
    link(Link),
    image(Image),
    input(Input),
    upload(Upload),
    picker(Picker),
    text(Text),
    /// A registered template by name (ADR 0006), spelled `stamp` since ADR 0034.
    stamp(Stamp),
    glyph(Glyph),
    /// A path-valued tag with a producer-fed multi-level option menu (ADR 0111).
    #[ui_acrete(has_id = "true")]
    tag(Tag),
    /// A native FoF chart (ADR 0112): in-process scene, state and interaction.
    #[ui_acrete(has_id = "true")]
    chart(Chart),
    /// A string-array display value shown as a segmented button group (ADR 0115 §5).
    chips(Chips),
}

#[cfg(feature = "ops")]
impl Accrete {
    pub fn cmp_id(&self, other: &Self) -> bool {
        let Some(id) = self.get_id() else {
            return false;
        };
        let Some(oid) = other.get_id() else {
            return false;
        };
        id == oid
    }
}

impl Accrete {
    /// If this node is a data-only payload, its value.
    pub fn payload_value(&self) -> Option<&Value> {
        match self {
            Self::payload(p) => Some(&p.value),
            _ => None,
        }
    }

    /// Read-only data path over the WIRE shape (ADR 0106): the expression's `$` is this node, and
    /// the result is a JSON value. Structural `patch` paths keep RFC 6901 in `replace_at`.
    pub fn get_at(&self, path: &str) -> Result<JsonValue, String> {
        let wire = serde_json::to_value(self).map_err(|e| e.to_string())?;
        crate::path::eval_expr(&wire, path)
    }

    /// Evaluate a data path spec — a string expression or a JSON template (ADR 0106) — on the
    /// node's wire shape.
    pub fn get_at_value(&self, spec: &Value) -> Result<JsonValue, String> {
        let wire = serde_json::to_value(self).map_err(|e| e.to_string())?;
        crate::path::eval(&wire, &crate::json::to_value(spec))
    }

    /// JSON Pointer (RFC 6901) segments, with `~1`/`~0` unescaping. The empty pointer is the whole document:
    /// a read takes it as identity, a write has no segment to land on and is refused by `with_pointer`
    /// (whole-node write is `set`). A `~` must be followed by `0` or `1`.
    fn pointer_segments(path: &str) -> Result<Vec<String>, String> {
        if path.is_empty() {
            return Ok(Vec::new());
        }
        let Some(rest) = path.strip_prefix('/') else {
            return Err(format!("pointer must start with '/': {path:?}"));
        };
        let mut segs = Vec::new();
        for seg in rest.split('/') {
            let bytes = seg.as_bytes();
            for (i, &c) in bytes.iter().enumerate() {
                if c == b'~' {
                    match bytes.get(i + 1) {
                        Some(&b'0') | Some(&b'1') => {}
                        _ => {
                            return Err(format!(
                                "pointer escape `~` must be followed by 0 or 1: {path:?}"
                            ));
                        }
                    }
                }
            }
            segs.push(seg.replace("~1", "/").replace("~0", "~"));
        }
        Ok(segs)
    }

    /// RFC 6901 array index: `0` or `[1-9][0-9]*`. `usize::parse` alone would take `03` and `+3`, turning a
    /// producer typo into a different target instead of an error.
    fn parse_index(seg: &str, path: &str) -> Result<usize, String> {
        let valid = match seg.as_bytes() {
            [b'0'] => true,
            [b'0', ..] => false,
            [b'1'..=b'9', rest @ ..] => rest.iter().all(u8::is_ascii_digit),
            _ => false,
        };
        if !valid {
            return Err(format!("bad array index {seg:?} at {path:?}"));
        }
        seg.parse::<usize>()
            .map_err(|_| format!("bad array index {seg:?} at {path:?}"))
    }

    /// Apply `f` to the value at `path`, then re-validate the whole node.
    /// The pointer works on the WIRE shape (serde field names) — the same
    /// vocabulary external producers see, no second path syntax (ADR 0005).
    /// On any miss, type violation, or invalid result the node is untouched
    /// (atomicity comes from the type system, not hand-written setters).
    fn with_pointer(
        &mut self,
        path: &str,
        f: impl FnOnce(JsonValue) -> Option<JsonValue>,
    ) -> Result<(), String> {
        let segs = Self::pointer_segments(path)?;
        let mut root = serde_json::to_value(&*self).map_err(|e| e.to_string())?;

        // Descend to the parent container (all but the last segment).
        let mut cur = &mut root;
        for seg in &segs[..segs.len().saturating_sub(1)] {
            cur = match cur {
                JsonValue::Object(map) => map
                    .get_mut(seg.as_str())
                    .ok_or_else(|| format!("pointer miss: {path:?} (no key {seg:?})"))?,
                JsonValue::Array(arr) => {
                    let idx = Self::parse_index(seg, path)?;
                    arr.get_mut(idx)
                        .ok_or_else(|| format!("pointer miss: {path:?} (no index {idx})"))?
                }
                _ => return Err(format!("pointer miss: {path:?} (hit non-container)")),
            };
        }

        // Last segment: apply f. Note RFC 6901 makes "/" the member keyed
        // "" (not the node itself), which the Object arm below handles.
        let Some(seg) = segs.last() else {
            return Err(format!("pointer has no segment to write: {path:?}"));
        };
        match cur {
            JsonValue::Object(map) => {
                let old = map
                    .remove(seg.as_str())
                    .ok_or_else(|| format!("pointer miss: {path:?} (no key {seg:?})"))?;
                let new = f(old).ok_or_else(|| format!("unsupported append at {path:?}"))?;
                map.insert(seg.clone(), new);
            }
            JsonValue::Array(arr) => {
                let idx = Self::parse_index(seg, path)?;
                let old = arr
                    .get_mut(idx)
                    .ok_or_else(|| format!("pointer miss: {path:?} (no index {idx})"))?;
                let take = std::mem::replace(old, JsonValue::Null);
                let new = f(take).ok_or_else(|| format!("unsupported append at {path:?}"))?;
                *old = new;
            }
            _ => return Err(format!("pointer miss: {path:?} (hit non-container)")),
        }

        let patched: Accrete =
            serde_json::from_value(root).map_err(|e| format!("patch rejected: {e}"))?;
        *self = patched;
        Ok(())
    }

    /// Replace the value at a JSON Pointer path (ADR 0005 `op: replace`).
    pub fn replace_at(&mut self, path: &str, value: JsonValue) -> Result<(), String> {
        self.with_pointer(path, |_| Some(value))
    }

    /// Extend the value at a JSON Pointer path (ADR 0005 `op: append`):
    /// string concatenation or array push. Other shapes are an error —
    /// the streaming-accumulator job of the retired positional merge.
    pub fn append_at(&mut self, path: &str, value: JsonValue) -> Result<(), String> {
        self.with_pointer(path, |mut old| match old {
            JsonValue::String(ref mut s) => match value {
                JsonValue::String(t) => {
                    s.push_str(&t);
                    Some(JsonValue::String(std::mem::take(s)))
                }
                // A non-string token into a string target is a producer error: refuse it
                // (None -> "unsupported append") rather than replace the accumulated stream.
                _ => None,
            },
            JsonValue::Array(mut a) => {
                a.push(value);
                Some(JsonValue::Array(a))
            }
            JsonValue::Null => Some(value),
            _ => None,
        })
    }
}

/// ADR 0080: the dumpable static vocabulary of accrete's wire. The walk starts at the one wire
/// root (`Accrete`) and follows the descriptors the derive emitted for every nested type, so a
/// new node kind or field joins the dump with no second list to keep in sync. `stage vocab`
/// prints this beside `content::wire_vocab()`.
pub fn wire_vocab() -> Value {
    acc::vocab_json(&[<Accrete as acc::Schema>::desc])
}

/// The seam between fluxen's JSON plane (serde_json) and acc's value plane (`acc::Value`):
/// both directions apply acc's JSON boundary conventions (`acc:` bytes, large integers as
/// decimal text literals), which is what the wire always did on those fields.
pub mod json {
    use super::Value;

    /// `acc::Value` → `serde_json::Value` through acc's boundary conventions (the same rendering
    /// JSON text uses: bytes become `acc:<base64>` strings, wide integers decimal text).
    pub fn to_value(value: &Value) -> serde_json::Value {
        // Serialize for `acc::Value` implements the boundary conventions; the only failure
        // shapes (non-finite floats, duplicate map keys) cannot come off the wire.
        serde_json::to_value(value).unwrap_or(serde_json::Value::Null)
    }

    /// `serde_json::Value` → `acc::Value` through the same conventions, borrowed (no clone of
    /// the object/array structure; only string payloads are copied).
    pub fn from_value(value: &serde_json::Value) -> Value {
        match value {
            serde_json::Value::Null => Value::Null,
            serde_json::Value::Bool(b) => Value::Bool(*b),
            serde_json::Value::Number(n) => {
                if let Some(i) = n.as_i64() {
                    Value::Int(i)
                } else if let Some(u) = n.as_u64() {
                    Value::Uint(u)
                } else {
                    Value::Float(n.as_f64().unwrap_or(0.0))
                }
            }
            // Strings carry the boundary conventions (`acc:` bytes, big decimal literals);
            // `acc::Value`'s Deserialize applies the same rule the text parser does.
            serde_json::Value::String(_) => {
                serde_json::from_value::<Value>(value.clone()).unwrap_or(Value::Null)
            }
            serde_json::Value::Array(items) => Value::List(items.iter().map(from_value).collect()),
            serde_json::Value::Object(map) => Value::Map(
                map.iter()
                    .map(|(k, v)| (k.clone(), from_value(v)))
                    .collect(),
            ),
        }
    }
}
