//! Codec wire-format contract: Json/acc round-trips of the action list,
//! plus the receive-side auto-detect that tells an action list apart from a
//! host envelope (ADR 0021 decision 6).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use acc::{Decode, Encode};
use content::codec::{ActiveCodec, CodecType};
use content::{AppendOp, Content, Influx, MoveOp, PatchKind, PatchOp, RemoveOp, SetData, SetOp};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Payload {
    n: i64,
    s: String,
}

impl Encode for Payload {
    fn encode(&self, w: &mut acc::Writer) -> Result<(), acc::Error> {
        self.n.encode(w)?;
        self.s.encode(w)
    }
}

impl Decode for Payload {
    fn decode(r: &mut acc::Reader<'_>) -> Result<Self, acc::Error> {
        let n = i64::decode(r)?;
        let s = String::decode(r)?;
        Ok(Self { n, s })
    }
}

/// A frame is the action list itself — there is no envelope in this crate.
type Frame<T> = Vec<Content<T>>;

fn sample() -> Frame<Payload> {
    vec![Content::Append(AppendOp {
        slot: "chat".into(),
        position: 0,
        data: vec![Payload {
            n: 7,
            s: "hi".into(),
        }],
    })]
}

fn codec(t: CodecType) -> ActiveCodec {
    ActiveCodec::new(t)
}

#[test]
fn json_roundtrip_preserves_the_action_list() {
    let c = codec(CodecType::Json);
    let m = sample();
    let bytes = c.encode(&m).expect("encode");
    let back: Frame<Payload> = c.decode(&bytes).expect("decode");
    assert_eq!(
        serde_json::to_value(&back).unwrap(),
        serde_json::to_value(&m).unwrap()
    );
}

#[test]
fn acc_roundtrip_preserves_the_action_list() {
    let c = codec(CodecType::Acc);
    let m = sample();
    let bytes = c.encode(&m).expect("encode");
    let back: Frame<Payload> = c.decode(&bytes).expect("decode");
    assert_eq!(
        serde_json::to_value(&back).unwrap(),
        serde_json::to_value(&m).unwrap()
    );
}

#[test]
fn action_wire_names_are_lowercase() {
    let cases = [
        (
            Content::Set(SetOp::<Payload> {
                slot: "e".into(),
                data: Some(SetData::Node(Payload {
                    n: 1,
                    s: "x".into(),
                })),
            }),
            "set",
        ),
        (
            Content::Append(AppendOp {
                slot: "e".into(),
                position: 0,
                data: vec![Payload {
                    n: 1,
                    s: "x".into(),
                }],
            }),
            "append",
        ),
        (
            Content::Move(MoveOp {
                slot: "chat".into(),
                id: "r1".into(),
                position: -1,
            }),
            "move",
        ),
        (
            Content::Remove(RemoveOp {
                slot: "e".into(),
                id: "x".into(),
            }),
            "remove",
        ),
        (
            Content::Patch(PatchOp {
                slot: "e".into(),
                id: None,
                path: "/a/b".into(),
                op: PatchKind::Replace,
                value: json!(1),
            }),
            "patch",
        ),
    ];
    for (c, name) in cases {
        let v = serde_json::to_value(&c).unwrap();
        assert_eq!(v["action"], json!(name), "wire name for {name}");
    }
}

#[test]
fn patch_op_wire_shape() {
    let v = serde_json::to_value(PatchKind::Append).unwrap();
    assert_eq!(v, json!("append"));
    assert_eq!(
        serde_json::from_value::<PatchKind>(json!("replace")).unwrap(),
        PatchKind::Replace
    );
    // Patch is self-describing: op is a required wire field
    let p: PatchOp = serde_json::from_value(json!({
        "slot": "e", "path": "/x", "op": "append", "value": "tok"
    }))
    .unwrap();
    assert_eq!(p.id, None);
    assert_eq!(p.op, PatchKind::Append);
}

#[test]
fn influx_no_longer_carries_method_or_channel() {
    // ADR 0005: `method` was the positional-merge knob — retired with join.
    let v = json!({ "slot": "e", "data": { "n": 1, "s": "x" } });
    let inf: Influx<Payload> = serde_json::from_value(v).unwrap();
    let back = serde_json::to_value(&inf).unwrap();
    assert_eq!(back, json!({ "slot": "e", "data": { "n": 1, "s": "x" } }));
}

#[test]
fn a_frame_is_an_array_and_a_bare_action_is_not_a_frame() {
    let v = serde_json::to_value(sample()).unwrap();
    assert!(v.is_array(), "the frame itself is the array");
    assert_eq!(v[0]["action"], json!("append"));
    // One action on its own is not a frame: the wire is a list, always.
    assert!(serde_json::from_value::<Frame<Value>>(json!({ "action": "empty" })).is_err());
    assert_eq!(
        serde_json::from_value::<Frame<Value>>(json!([{ "action": "empty" }]))
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn an_envelope_is_not_a_frame() {
    // The envelope belongs to the host (ADR 0021 decision 6): a `Message`-shaped
    // frame must fail to decode here, and the auto-detect says why.
    let envelope = json!({ "ev": "draw", "sender": "s", "content": [{ "action": "empty" }] });
    let bytes = serde_json::to_vec(&envelope).unwrap();
    assert!(
        codec(CodecType::Json)
            .decode::<Frame<Value>>(&bytes)
            .is_err()
    );
    let err = codec(CodecType::Json)
        .decode_auto::<Frame<Value>>(&bytes)
        .expect_err("envelope refused");
    assert!(
        err.to_string().contains("envelope"),
        "the refusal names the reason: {err}"
    );
}

#[test]
fn cross_codec_strict_decode_still_errors() {
    // explicit decode() stays strict: wrong codec must fail loudly
    let bytes = codec(CodecType::Json).encode(&sample()).unwrap();
    let r = codec(CodecType::Acc).decode::<Frame<Payload>>(&bytes);
    assert!(r.is_err());
}

#[test]
fn decode_auto_accepts_json_and_acc_regardless_of_self() {
    // receiver-side auto-detect: frame shape decides, not the pinned codec
    let json_bytes = codec(CodecType::Json).encode(&sample()).unwrap();
    let acc_bytes = codec(CodecType::Acc).encode(&sample()).unwrap();
    for self_variant in [CodecType::Json, CodecType::Acc] {
        let c = codec(self_variant);
        let a: Frame<Payload> = c.decode_auto(&json_bytes).expect("json auto");
        let b: Frame<Payload> = c.decode_auto(&acc_bytes).expect("acc auto");
        assert_eq!(
            serde_json::to_value(&a).unwrap(),
            serde_json::to_value(sample()).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&b).unwrap(),
            serde_json::to_value(sample()).unwrap()
        );
    }
}

#[test]
fn decode_auto_rejects_garbage() {
    let c = codec(CodecType::Acc);
    assert!(c.decode_auto::<Frame<Payload>>(b"not a frame").is_err());
    assert!(c.decode_auto::<Frame<Payload>>(b"[\"nope\"]").is_err());
}

#[test]
fn decode_auto_skips_leading_whitespace_on_json() {
    // A JSON frame may arrive with leading whitespace (a hand-written or pretty-printed
    // sender). serde_json accepts it, so auto-detect must not refuse it as "not json/acc".
    let json_bytes = codec(CodecType::Json).encode(&sample()).unwrap();
    let mut padded = Vec::new();
    padded.extend_from_slice(b"\n\t ");
    padded.extend_from_slice(&json_bytes);
    let c = codec(CodecType::Acc);
    let decoded: Frame<Payload> = c.decode_auto(&padded).expect("leading whitespace");
    assert_eq!(
        serde_json::to_value(&decoded).unwrap(),
        serde_json::to_value(sample()).unwrap()
    );
}

#[test]
fn codec_type_from_str_accepts_both_names() {
    assert_eq!("json".parse::<CodecType>().unwrap(), CodecType::Json);
    assert_eq!("acc".parse::<CodecType>().unwrap(), CodecType::Acc);
    assert!("bincode".parse::<CodecType>().is_err());
}

#[test]
fn codec_as_type_roundtrips() {
    for t in [CodecType::Json, CodecType::Acc] {
        assert_eq!(codec(t).as_type(), t);
    }
}
