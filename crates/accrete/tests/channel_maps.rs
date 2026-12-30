#![allow(missing_docs)]
use accrete::{DestBind, DestMap, SlotBind, SlotMap};

#[test]
fn channel_maps_are_ordered_typed_maps_and_round_trip_acc_wire() {
    let mut bindings = acc::Map::new();
    bindings.insert("value", SlotBind { name: Some("draft".into()), ..Default::default() });
    bindings.insert("options", SlotBind { name: Some("menu.rows".into()), ..Default::default() });
    let map = SlotMap::from_map(bindings);
    let json = serde_json::to_value(&map).unwrap();
    assert_eq!(json["value"]["name"], "draft");
    assert_eq!(json["options"]["name"], "menu.rows");
    assert_eq!(map.bind("value").unwrap().name.as_deref(), Some("draft"));
    let mut w = acc::Writer::new();
    acc::Encode::encode(&map, &mut w).unwrap();
    let bytes = w.into_vec();
    let mut r = acc::Reader::new(&bytes);
    let back = <SlotMap as acc::Decode>::decode(&mut r).unwrap();
    r.finish().unwrap();
    assert_eq!(back, map);
    // Map keys retain insertion order (Map<T> is ordered, like IndexMap).
    assert_eq!(map.0.keys().collect::<Vec<_>>(), vec!["value", "options"]);

    let mut db = acc::Map::new();
    db.insert("pick", DestBind { name: Some("menu.pick".into()), ..Default::default() });
    let dmap = DestMap::from_map(db);
    assert_eq!(serde_json::to_value(&dmap).unwrap()["pick"]["name"], "menu.pick");
    let mut w = acc::Writer::new();
    acc::Encode::encode(&dmap, &mut w).unwrap();
    let bytes = w.into_vec();
    let mut r = acc::Reader::new(&bytes);
    assert_eq!(<DestMap as acc::Decode>::decode(&mut r).unwrap(), dmap);
}

#[test]
fn picker_live_channels_round_trip_and_prefetch_defaults_to_two() {
    let a: accrete::Accrete = serde_json::from_value(serde_json::json!({
        "type": "picker",
        "id": "p",
        "attrs": {"prefetch": 0},
        "slot": {"options": {"name": "menu.rows"}},
        "dest": {
            "query": {"name": "menu.search"},
            "load": {"name": "menu.load"},
            "pick": {"name": "menu.pick"}
        }
    }))
    .unwrap();
    let accrete::Accrete::picker(p) = a else { panic!("not picker") };
    assert_eq!(p.prefetch(), 0);
    assert!(p.query_sink().is_some());
    assert!(p.load_sink().is_some());
    assert!(p.pick_sink().is_some());
    let plain: accrete::Accrete = serde_json::from_value(serde_json::json!({"type": "picker"})).unwrap();
    let accrete::Accrete::picker(plain) = plain else { panic!("not picker") };
    assert_eq!(plain.prefetch(), 2);
}
