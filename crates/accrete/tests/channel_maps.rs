#![allow(missing_docs)]
use accrete::{DestBind, DestMap, SlotBind, SlotMap, Value};
use std::collections::BTreeMap;

#[test]
fn channel_maps_serialize_as_objects_and_round_trip_acc_wire() {
    let mut slots = BTreeMap::new();
    slots.insert(
        "value".into(),
        SlotBind { name: Some("draft".into()), default: Some(Value::Str(String::new())), ..Default::default() },
    );
    slots.insert("options".into(), SlotBind { name: Some("menu.rows".into()), ..Default::default() });
    let map = SlotMap(slots);
    let json = serde_json::to_value(&map).unwrap();
    assert_eq!(json["value"]["name"], "draft");
    assert_eq!(json["options"]["name"], "menu.rows");
    let mut w = acc::Writer::new();
    acc::Encode::encode(&map, &mut w).unwrap();
    let bytes = w.into_vec();
    let mut r = acc::Reader::new(&bytes);
    let back = <SlotMap as acc::Decode>::decode(&mut r).unwrap();
    r.finish().unwrap();
    assert_eq!(back, map);

    let mut dests = BTreeMap::new();
    dests.insert("pick".into(), DestBind { name: Some("menu.pick".into()), ..Default::default() });
    let dmap = DestMap(dests);
    assert_eq!(serde_json::to_value(&dmap).unwrap()["pick"]["name"], "menu.pick");
    let mut w = acc::Writer::new();
    acc::Encode::encode(&dmap, &mut w).unwrap();
    let bytes = w.into_vec();
    let mut r = acc::Reader::new(&bytes);
    assert_eq!(<DestMap as acc::Decode>::decode(&mut r).unwrap(), dmap);
}
