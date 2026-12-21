//! The `acc` wire codec for the action list and the uplink outflow (ADR 0080).
//!
//! The action list is the one hand-written schema-driven type: a leading byte carries the
//! action kind in its low 4 bits and the payload's optional-field presence bits above it (the
//! same packing the `Accrete` node header uses), followed by the payload fields in declaration
//! order. Every declared value carries no type byte; a variable value carries its own length
//! or count prefix.

use crate::{
    AppendOp, Content, Influx, InfluxTmpl, MoveOp, Outflow, PatchKind, PatchOp, RemoveOp, SetData,
    SetOp, StampOp,
};
use acc::{
    Decode, Encode, Error, FieldDesc, Reader, Records, Schema, TypeDesc, VariantDesc, Writer,
};
use serde_json::{Map, Value};

const KIND_CREATE: u8 = 0;
const KIND_TMPL: u8 = 1;
const KIND_SET: u8 = 2;
const KIND_APPEND: u8 = 3;
const KIND_REMOVE: u8 = 4;
const KIND_MOVE: u8 = 5;
const KIND_PATCH: u8 = 6;
const KIND_EMPTY: u8 = 7;
const KIND_STAMP: u8 = 8;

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
        let records = Records::decode(r)?;
        Ok(StampOp {
            data: stamp_rows(&name, records)?,
            name,
        })
    }
}

/// A stamp's parameter maps as one struct array: the field names once (from the first row — a
/// `serde_json::Map` is ordered, so the order is the same on both sides), then one value list per
/// row in that order. Refused unless every row names the same fields: a batch instantiates one
/// template, so its rows are one parameter struct; fields that differ are not a batch.
fn stamp_records(stamp: &StampOp) -> Result<Records, Error> {
    let Some(first) = stamp.data.first() else {
        return Ok(Records::default());
    };
    let keys: Vec<String> = first.keys().cloned().collect();
    for (i, row) in stamp.data.iter().enumerate() {
        if row.len() != keys.len() || keys.iter().any(|k| !row.contains_key(k)) {
            return Err(Error::Value(format!(
                "stamp {:?}: data[{i}] does not name the same fields as data[0] ({keys:?}) — a batch is one parameter struct",
                stamp.name
            )));
        }
    }
    let rows = stamp
        .data
        .iter()
        .map(|row| keys.iter().map(|k| row[k].clone()).collect())
        .collect();
    Ok(Records { keys, rows })
}

/// The struct array back to parameter maps, each row keyed in the header's field order. A cell
/// count that does not match the header, or a repeated field name, is refused.
fn stamp_rows(name: &str, records: Records) -> Result<Vec<Map<String, Value>>, Error> {
    let Records { keys, rows } = records;
    let mut out = Vec::with_capacity(rows.len());
    for (i, cells) in rows.into_iter().enumerate() {
        if cells.len() != keys.len() {
            return Err(Error::Value(format!(
                "stamp {name:?}: data[{i}] has {} cells, the header names {} fields",
                cells.len(),
                keys.len()
            )));
        }
        let mut map = Map::new();
        for (k, v) in keys.iter().zip(cells) {
            if map.insert(k.clone(), v).is_some() {
                return Err(Error::Value(format!(
                    "stamp {name:?}: the header repeats the field {k:?}"
                )));
            }
        }
        out.push(map);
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
        let position = if bits & 1 != 0 { i64::decode(r)? } else { 0 };
        let data = Vec::<T>::decode(r)?;
        Ok(AppendOp {
            slot,
            position,
            data,
        })
    }
}

impl Encode for RemoveOp {
    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        self.slot.encode(w)?;
        self.id.encode(w)
    }
}

impl Decode for RemoveOp {
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        let slot = String::decode(r)?;
        let id = String::decode(r)?;
        Ok(RemoveOp { slot, id })
    }
}

impl Encode for MoveOp {
    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        self.slot.encode(w)?;
        self.id.encode(w)?;
        self.position.encode(w)
    }
}

impl Decode for MoveOp {
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        let slot = String::decode(r)?;
        let id = String::decode(r)?;
        let position = i64::decode(r)?;
        Ok(MoveOp { slot, id, position })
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
                let position = if bits & 1 != 0 { i64::decode(r)? } else { 0 };
                let data = Vec::<T>::decode(r)?;
                Ok(Content::Append(AppendOp {
                    slot,
                    position,
                    data,
                }))
            }
            KIND_REMOVE => Ok(Content::Remove(RemoveOp::decode(r)?)),
            KIND_MOVE => Ok(Content::Move(MoveOp::decode(r)?)),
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
                    fields: &[req("name", "String"), req("data", "Records")],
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
                        opt("position", "i64"),
                        req("data", "Vec<T>"),
                    ],
                    payloads: &[],
                },
                VariantDesc {
                    name: "remove",
                    fields: &[req("slot", "String"), req("id", "String")],
                    payloads: &[],
                },
                VariantDesc {
                    name: "move",
                    fields: &[
                        req("slot", "String"),
                        req("id", "String"),
                        req("position", "i64"),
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
