//! The `acc` wire codec for the action list and the uplink outflow (ADR 0080).
//!
//! The action list is the one hand-written schema-driven type: a leading byte carries the
//! action kind in its low 4 bits and the payload's optional-field presence bits above it (the
//! same packing the `Accrete` node header uses), followed by the payload fields in declaration
//! order. Every declared value carries no type byte; a variable value carries its own length
//! or count prefix.

use crate::{
    AppendOp, Content, FillOp, Influx, InfluxTmpl, MoveOp, Outflow, PatchKind, PatchOp, RemoveOp,
    SetData, SetOp, StampOp,
};
use acc::{
    Decode, Encode, Error, Field, FieldDesc, Reader, Schema, Spec, TypeDesc, TypedRecords,
    VariantDesc, Writer, Value,
};

const KIND_CREATE: u8 = 0;
const KIND_TMPL: u8 = 1;
const KIND_SET: u8 = 2;
const KIND_APPEND: u8 = 3;
const KIND_REMOVE: u8 = 4;
const KIND_MOVE: u8 = 5;
const KIND_PATCH: u8 = 6;
const KIND_EMPTY: u8 = 7;
const KIND_STAMP: u8 = 8;
const KIND_FILL: u8 = 9;

impl Encode for PatchKind {
    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        w.put_u8(match self {
            PatchKind::Replace => 0,
            PatchKind::Append => 1,
        });
        Ok(())
    }
}

impl Decode for PatchKind {
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        match r.get_u8()? {
            0 => Ok(PatchKind::Replace),
            1 => Ok(PatchKind::Append),
            other => Err(Error::Variant(other, "PatchKind")),
        }
    }
}

impl Encode for Outflow {
    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        let bits = u64::from(self.id.is_some());
        acc::write_bits(w, bits, 1);
        self.dest.encode(w)?;
        if let Some(id) = &self.id {
            id.encode(w)?;
        }
        self.data.encode(w)
    }
}

impl Decode for Outflow {
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        let bits = acc::read_bits(r, 1)?;
        let dest = String::decode(r)?;
        let id = if bits & 1 != 0 {
            Some(String::decode(r)?)
        } else {
            None
        };
        let data = Value::decode(r)?;
        Ok(Outflow { dest, id, data })
    }
}

impl<T: Encode> Encode for Influx<T> {
    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        self.slot.encode(w)?;
        self.data.encode(w)
    }
}

impl<T: Decode> Decode for Influx<T> {
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        let slot = String::decode(r)?;
        let data = T::decode(r)?;
        Ok(Influx { slot, data })
    }
}

impl Encode for InfluxTmpl {
    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        self.name.encode(w)?;
        self.params.encode(w)?;
        self.data.encode(w)
    }
}

impl Decode for InfluxTmpl {
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        let name = String::decode(r)?;
        let params = Vec::<String>::decode(r)?;
        let data = Value::decode(r)?;
        Ok(InfluxTmpl { name, params, data })
    }
}

impl Encode for StampOp {
    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        self.name.encode(w)?;
        stamp_records(self)?.encode(w)
    }
}

impl Decode for StampOp {
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        let name = String::decode(r)?;
        let records = TypedRecords::decode(r)?;
        Ok(StampOp {
            data: stamp_rows(&name, records)?,
            name,
            schema: None,
        })
    }
}

/// A stamp's parameter maps as one `TypedRecords` struct array (ADR 0083). The schema is the
/// explicit one when the action named it, otherwise inferred from the first row; once chosen it
/// is the type contract for every cell. Field names live in the header once, cells carry no
/// variant tag. A ragged batch or a wrong cell type is an encode error — never a `Records`
/// fallback.
fn stamp_records(stamp: &StampOp) -> Result<TypedRecords, Error> {
    let schema = stamp_schema(stamp)?;
    Ok(TypedRecords {
        schema,
        rows: stamp.data.clone(),
    })
}

fn stamp_schema(stamp: &StampOp) -> Result<Spec, Error> {
    if let Some(schema) = &stamp.schema {
        return match schema {
            Spec::Struct { fields, .. } if !fields.is_empty() => Ok(schema.clone()),
            Spec::Struct { .. } => Err(Error::Value(format!(
                "stamp {:?}: schema must declare at least one field",
                stamp.name
            ))),
            _ => Err(Error::Value(format!(
                "stamp {:?}: the schema must be a top-level struct",
                stamp.name
            ))),
        };
    }
    let Some(first) = stamp.data.first() else {
        return Ok(zero_field_schema());
    };
    let Some(first_map) = first.as_map() else {
        return Err(Error::Value(format!(
            "stamp {:?}: data[0] is not a parameter map",
            stamp.name
        )));
    };
    if first_map.is_empty() {
        for (i, row) in stamp.data.iter().enumerate() {
            let empty = row.as_map().is_some_and(<[_]>::is_empty);
            if !empty && row.as_map().is_some() {
                return Err(Error::Value(format!(
                    "stamp {:?}: data[{i}] does not name the same fields as data[0] ([]) — a batch is one parameter struct",
                    stamp.name
                )));
            }
            if row.as_map().is_none() {
                return Err(Error::Value(format!(
                    "stamp {:?}: data[{i}] is not a parameter map",
                    stamp.name
                )));
            }
        }
        return Ok(zero_field_schema());
    }
    let keys: Vec<String> = first_map.iter().map(|(k, _)| k.clone()).collect();
    for (i, row) in stamp.data.iter().enumerate() {
        let Some(map) = row.as_map() else {
            return Err(Error::Value(format!(
                "stamp {:?}: data[{i}] is not a parameter map",
                stamp.name
            )));
        };
        if map.len() != keys.len() || keys.iter().any(|k| !map.iter().any(|(mk, _)| mk == k)) {
            return Err(Error::Value(format!(
                "stamp {:?}: data[{i}] does not name the same fields as data[0] ({keys:?}) — a batch is one parameter struct",
                stamp.name
            )));
        }
    }
    let fields = first_map
        .iter()
        .map(|(key, value)| Field {
            name: key.clone(),
            ty: infer_type(value),
            optional: false,
        })
        .collect();
    Ok(Spec::structure(fields))
}

fn infer_type(value: &Value) -> Spec {
    match value {
        Value::Null => Spec::Variant,
        Value::Bool(_) => Spec::Bool,
        Value::Int(_) => Spec::I64,
        Value::Uint(_) => Spec::U64,
        Value::Float(_) => Spec::F64,
        Value::Str(_) => Spec::Str,
        Value::Bytes(_) => Spec::Bytes,
        Value::List(_) | Value::Map(_) => Spec::Variant,
    }
}

/// `TypedRecords` requires a declared struct field even when the rows are empty maps. A stamp
/// with no parameters has no field to name, so one optional `null` field carries the row count
/// (the presence corner keeps each empty row one byte). The decoder returns `{}` rows.
fn zero_field_schema() -> Spec {
    Spec::Struct {
        fields: vec![Field {
            name: String::new(),
            ty: Spec::Null,
            optional: true,
        }],
        open: false,
        children: None,
    }
}

/// The typed struct array back to parameter maps, keyed in the schema's field order. The decode
/// side trusts the schema's own field order; a value that is not an object is malformed.
fn stamp_rows(name: &str, records: TypedRecords) -> Result<Vec<Value>, Error> {
    let mut out = Vec::with_capacity(records.rows.len());
    for (i, row) in records.rows.into_iter().enumerate() {
        match row {
            Value::Map(_) => out.push(row),
            _ => {
                return Err(Error::Value(format!(
                    "stamp {name:?}: data[{i}] is not a parameter map"
                )));
            }
        }
    }
    Ok(out)
}

const SET_NONE: u8 = 0;
const SET_NODE: u8 = 1;
const SET_ROWS: u8 = 2;

fn set_shape<T>(set: &SetOp<T>) -> u8 {
    match &set.data {
        None => SET_NONE,
        Some(SetData::Node(_)) => SET_NODE,
        Some(SetData::Rows(_)) => SET_ROWS,
    }
}

fn encode_set_data<T: Encode>(w: &mut Writer, data: &Option<SetData<T>>) -> Result<(), Error> {
    match data {
        None => Ok(()),
        Some(SetData::Node(node)) => node.encode(w),
        Some(SetData::Rows(rows)) => rows.encode(w),
    }
}

fn decode_set_data<T: Decode>(r: &mut Reader<'_>, shape: u8) -> Result<Option<SetData<T>>, Error> {
    match shape {
        SET_NONE => Ok(None),
        SET_NODE => Ok(Some(SetData::Node(T::decode(r)?))),
        SET_ROWS => Ok(Some(SetData::Rows(Vec::<T>::decode(r)?))),
        other => Err(Error::Variant(other, "SetData")),
    }
}

impl<T: Encode> Encode for SetOp<T> {
    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        w.put_u8(set_shape(self));
        self.slot.encode(w)?;
        encode_set_data(w, &self.data)
    }
}

impl<T: Decode> Decode for SetOp<T> {
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        let shape = r.get_u8()?;
        let slot = String::decode(r)?;
        let data = decode_set_data(r, shape)?;
        Ok(SetOp { slot, data })
    }
}

impl<T: Encode> Encode for AppendOp<T> {
    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        let bits = u64::from(self.position != 0);
        acc::write_bits(w, bits, 1);
        self.slot.encode(w)?;
        self.path.encode(w)?;
        if self.position != 0 {
            self.position.encode(w)?;
        }
        self.data.encode(w)
    }
}

impl<T: Decode> Decode for AppendOp<T> {
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        let bits = acc::read_bits(r, 1)?;
        let slot = String::decode(r)?;
        let path = Vec::<String>::decode(r)?;
        let position = if bits & 1 != 0 { i64::decode(r)? } else { 0 };
        let data = Vec::<T>::decode(r)?;
        Ok(AppendOp {
            slot,
            path,
            position,
            data,
        })
    }
}

impl Encode for RemoveOp {
    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        self.slot.encode(w)?;
        self.path.encode(w)?;
        self.id.encode(w)
    }
}

impl Decode for RemoveOp {
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        let slot = String::decode(r)?;
        let path = Vec::<String>::decode(r)?;
        let id = String::decode(r)?;
        Ok(RemoveOp { slot, path, id })
    }
}

impl Encode for MoveOp {
    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        self.slot.encode(w)?;
        self.path.encode(w)?;
        self.id.encode(w)?;
        self.position.encode(w)
    }
}

impl Decode for MoveOp {
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        let slot = String::decode(r)?;
        let path = Vec::<String>::decode(r)?;
        let id = String::decode(r)?;
        let position = i64::decode(r)?;
        Ok(MoveOp { slot, path, id, position })
    }
}

impl<T: Encode> Encode for FillOp<T> {
    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        let mut bits = 0u64;
        if !self.path.is_empty() { bits |= 1; }
        if self.token.is_some() { bits |= 2; }
        acc::write_bits(w, bits, 2);
        self.slot.encode(w)?;
        if !self.path.is_empty() { self.path.encode(w)?; }
        self.data.encode(w)?;
        if let Some(token) = &self.token { token.encode(w)?; }
        Ok(())
    }
}

impl<T: Decode> Decode for FillOp<T> {
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        let bits = acc::read_bits(r, 2)?;
        let slot = String::decode(r)?;
        let path = if bits & 1 != 0 { Vec::<String>::decode(r)? } else { Vec::new() };
        let data = Vec::<T>::decode(r)?;
        let token = if bits & 2 != 0 { Some(String::decode(r)?) } else { None };
        Ok(FillOp { slot, path, data, token })
    }
}

impl Encode for PatchOp {
    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        let bits = u64::from(self.id.is_some());
        acc::write_bits(w, bits, 1);
        self.slot.encode(w)?;
        if let Some(id) = &self.id {
            id.encode(w)?;
        }
        self.path.encode(w)?;
        self.op.encode(w)?;
        self.value.encode(w)
    }
}

impl Decode for PatchOp {
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        let bits = acc::read_bits(r, 1)?;
        let slot = String::decode(r)?;
        let id = if bits & 1 != 0 {
            Some(String::decode(r)?)
        } else {
            None
        };
        let path = String::decode(r)?;
        let op = PatchKind::decode(r)?;
        let value = Value::decode(r)?;
        Ok(PatchOp {
            slot,
            id,
            path,
            op,
            value,
        })
    }
}

impl<T: Encode> Encode for Content<T> {
    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        match self {
            Content::Create(influx) => {
                w.put_u8(KIND_CREATE);
                influx.encode(w)
            }
            Content::Tmpl(tmpl) => {
                w.put_u8(KIND_TMPL);
                tmpl.encode(w)
            }
            Content::Stamp(stamp) => {
                w.put_u8(KIND_STAMP);
                stamp.encode(w)
            }
            Content::Set(set) => {
                w.put_u8(KIND_SET | (set_shape(set) << 4));
                set.slot.encode(w)?;
                encode_set_data(w, &set.data)
            }
            Content::Append(append) => {
                let bits = u64::from(append.position != 0);
                w.put_u8(KIND_APPEND | ((bits as u8) << 4));
                append.slot.encode(w)?;
                append.path.encode(w)?;
                if append.position != 0 {
                    append.position.encode(w)?;
                }
                append.data.encode(w)
            }
            Content::Remove(remove) => {
                w.put_u8(KIND_REMOVE);
                remove.encode(w)
            }
            Content::Move(mv) => {
                w.put_u8(KIND_MOVE);
                mv.encode(w)
            }
            Content::Fill(fill) => {
                w.put_u8(KIND_FILL);
                fill.encode(w)
            }
            Content::Patch(patch) => {
                let bits = u64::from(patch.id.is_some());
                w.put_u8(KIND_PATCH | ((bits as u8) << 4));
                patch.slot.encode(w)?;
                if let Some(id) = &patch.id {
                    id.encode(w)?;
                }
                patch.path.encode(w)?;
                patch.op.encode(w)?;
                patch.value.encode(w)
            }
            Content::Empty => {
                w.put_u8(KIND_EMPTY);
                Ok(())
            }
        }
    }
}

impl<T: Decode> Decode for Content<T> {
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        let head = r.get_u8()?;
        let kind = head & 0x0f;
        let bits = (head >> 4) as u64;
        match kind {
            KIND_CREATE => Ok(Content::Create(Influx::<T>::decode(r)?)),
            KIND_TMPL => Ok(Content::Tmpl(InfluxTmpl::decode(r)?)),
            KIND_STAMP => Ok(Content::Stamp(StampOp::decode(r)?)),
            KIND_SET => {
                let shape = head >> 4;
                let slot = String::decode(r)?;
                let data = decode_set_data(r, shape)?;
                Ok(Content::Set(SetOp { slot, data }))
            }
            KIND_APPEND => {
                let slot = String::decode(r)?;
                let path = Vec::<String>::decode(r)?;
                let position = if bits & 1 != 0 { i64::decode(r)? } else { 0 };
                let data = Vec::<T>::decode(r)?;
                Ok(Content::Append(AppendOp {
                    slot,
                    path,
                    position,
                    data,
                }))
            }
            KIND_REMOVE => Ok(Content::Remove(RemoveOp::decode(r)?)),
            KIND_MOVE => Ok(Content::Move(MoveOp::decode(r)?)),
            KIND_FILL => Ok(Content::Fill(FillOp::decode(r)?)),
            KIND_PATCH => {
                let slot = String::decode(r)?;
                let id = if bits & 1 != 0 {
                    Some(String::decode(r)?)
                } else {
                    None
                };
                let path = String::decode(r)?;
                let op = PatchKind::decode(r)?;
                let value = Value::decode(r)?;
                Ok(Content::Patch(PatchOp {
                    slot,
                    id,
                    path,
                    op,
                    value,
                }))
            }
            KIND_EMPTY => Ok(Content::Empty),
            other => Err(Error::Variant(other, "Content")),
        }
    }
}

impl Schema for Content<()> {
    fn desc() -> &'static TypeDesc {
        static DESC: TypeDesc = TypeDesc {
            name: "Content",
            is_enum: true,
            children: false,
            fields: &[],
            variants: &[
                VariantDesc {
                    name: "create",
                    fields: &[req("slot", "String"), req("data", "T")],
                    payloads: &[],
                },
                VariantDesc {
                    name: "tmpl",
                    fields: &[
                        req("name", "String"),
                        req("params", "Vec<String>"),
                        req("data", "Value"),
                    ],
                    payloads: &[],
                },
                VariantDesc {
                    name: "stamp",
                    fields: &[
                        req("name", "String"),
                        opt("schema", "Option<Spec>"),
                        req("data", "TypedRecords"),
                    ],
                    payloads: &[],
                },
                VariantDesc {
                    name: "set",
                    fields: &[
                        req("slot", "String"),
                        FieldDesc {
                            name: "data",
                            ty: "Option<SetData<T>>",
                            optional: true,
                            child: Some(set_data_desc),
                        },
                    ],
                    payloads: &[],
                },
                VariantDesc {
                    name: "append",
                    fields: &[
                        req("slot", "String"),
                        opt("path", "Vec<String>"),
                        opt("position", "i64"),
                        req("data", "Vec<T>"),
                    ],
                    payloads: &[],
                },
                VariantDesc {
                    name: "remove",
                    fields: &[
                        req("slot", "String"),
                        opt("path", "Vec<String>"),
                        req("id", "String"),
                    ],
                    payloads: &[],
                },
                VariantDesc {
                    name: "move",
                    fields: &[
                        req("slot", "String"),
                        opt("path", "Vec<String>"),
                        req("id", "String"),
                        req("position", "i64"),
                    ],
                    payloads: &[],
                },
                VariantDesc {
                    name: "fill",
                    fields: &[
                        req("slot", "String"),
                        opt("path", "Vec<String>"),
                        req("data", "Vec<T>"),
                        opt("token", "Option<String>"),
                    ],
                    payloads: &[],
                },
                VariantDesc {
                    name: "patch",
                    fields: &[
                        req("slot", "String"),
                        opt("id", "Option<String>"),
                        req("path", "String"),
                        FieldDesc {
                            name: "op",
                            ty: "PatchKind",
                            optional: false,
                            child: Some(<PatchKind as Schema>::desc),
                        },
                        req("value", "Value"),
                    ],
                    payloads: &[],
                },
                VariantDesc {
                    name: "empty",
                    fields: &[],
                    payloads: &[],
                },
            ],
        };
        &DESC
    }
}

const fn req(name: &'static str, ty: &'static str) -> FieldDesc {
    FieldDesc {
        name,
        ty,
        optional: false,
        child: None,
    }
}

const fn opt(name: &'static str, ty: &'static str) -> FieldDesc {
    FieldDesc {
        name,
        ty,
        optional: true,
        child: None,
    }
}

fn set_data_desc() -> &'static TypeDesc {
    static DESC: TypeDesc = TypeDesc {
        name: "SetData",
        is_enum: true,
        children: false,
        fields: &[],
        variants: &[
            VariantDesc {
                name: "absent",
                fields: &[],
                payloads: &[],
            },
            VariantDesc {
                name: "node",
                fields: &[req("0", "T")],
                payloads: &[],
            },
            VariantDesc {
                name: "rows",
                fields: &[req("0", "Vec<T>")],
                payloads: &[],
            },
        ],
    };
    &DESC
}

impl Schema for PatchKind {
    fn desc() -> &'static TypeDesc {
        static DESC: TypeDesc = TypeDesc {
            name: "PatchKind",
            is_enum: true,
            children: false,
            fields: &[],
            variants: &[
                VariantDesc {
                    name: "replace",
                    fields: &[],
                    payloads: &[],
                },
                VariantDesc {
                    name: "append",
                    fields: &[],
                    payloads: &[],
                },
            ],
        };
        &DESC
    }
}

impl Schema for Outflow {
    fn desc() -> &'static TypeDesc {
        static DESC: TypeDesc = TypeDesc {
            name: "Outflow",
            is_enum: false,
            children: false,
            fields: &[
                req("dest", "String"),
                opt("id", "Option<String>"),
                req("data", "Value"),
            ],
            variants: &[],
        };
        &DESC
    }
}

/// The dumpable vocabulary of the content layer: the two wire roots (the action list and the
/// uplink outflow); every nested type is reached through the descriptors.
pub fn wire_vocab() -> Value {
    acc::vocab_json(&[<Content<()> as Schema>::desc, <Outflow as Schema>::desc])
}
