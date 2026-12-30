#![allow(missing_docs)]
use accrete::{DestMap, SlotBind, SlotMap, Value};

fn bind_obj(name: &str, default: &str) -> Value {
    Value::Map(vec![
        ("name".into(), Value::Str(name.into())),
        ("default".into(), Value::Str(default.into())),
    ])
}

#[test]
fn channel_maps_are_ordered_dynamic_variant_maps_and_round_trip_acc_wire() {
    let map = SlotMap::from_pairs(vec![("value", bind_obj("draft", "")), ("options", bind_obj("menu.rows", ""))]);
    let json = serde_json::to_value(&map).unwrap();
    assert_eq!(json["value"]["name"], "draft");
    assert_eq!(json["options"]["name"], "menu.rows");
    assert_eq!(map.bind("value").unwrap(), SlotBind { name: Some("draft".into()), default: Some(Value::Str("".into())), ..Default::default() });
    let mut w = acc::Writer::new();
    acc::Encode::encode(&map, &mut w).unwrap();
    let bytes = w.into_vec();
    let mut r = acc::Reader::new(&bytes);
    let back = <SlotMap as acc::Decode>::decode(&mut r).unwrap();
    r.finish().unwrap();
    assert_eq!(back, map);
    // Map keys retain insertion order (Map<T> is ordered, like IndexMap).
    let pairs = match &map.0 { Value::Map(p) => p, _ => panic!("map") };
    assert_eq!(pairs[0].0, "value");
    assert_eq!(pairs[1].0, "options");

    let dmap = DestMap::from_pairs(vec![("pick", bind_obj("menu.pick", ""))]);
    assert_eq!(serde_json::to_value(&dmap).unwrap()["pick"]["name"], "menu.pick");
    let mut w = acc::Writer::new();
    acc::Encode::encode(&dmap, &mut w).unwrap();
    let bytes = w.into_vec();
    let mut r = acc::Reader::new(&bytes);
    assert_eq!(<DestMap as acc::Decode>::decode(&mut r).unwrap(), dmap);
}
