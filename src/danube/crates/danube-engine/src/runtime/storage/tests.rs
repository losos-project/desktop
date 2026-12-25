use super::*;

fn area(items: Value) -> Area {
    let Value::Object(items) = items else {
        panic!("items are an object");
    };
    Area {
        items,
        path: None,
        dirty: false,
    }
}

#[test]
fn get_takes_every_shape_of_keys() {
    let area = area(json!({"a": 1, "b": 2}));
    let get = |wanted| Value::Object(area.read(&wanted));
    assert_eq!(get(Value::Null), json!({"a": 1, "b": 2}));
    assert_eq!(get(json!("a")), json!({"a": 1}));
    assert_eq!(get(json!("z")), json!({}));
    assert_eq!(get(json!(["b", "z"])), json!({"b": 2}));
    assert_eq!(get(json!({"a": 9, "z": 9})), json!({"a": 1, "z": 9}));
    assert_eq!(get(json!(5)), json!({}));
}

#[test]
fn a_change_tells_the_old_value_and_the_new() {
    let mut area = area(json!({"a": 1, "b": 2}));
    assert!(area.remove(&json!(["z"])).is_empty());
    assert!(!area.dirty);
    let Value::Object(items) = json!({"a": 1, "b": 3, "c": 4}) else {
        unreachable!()
    };
    assert_eq!(
        Value::Object(area.set(&items)),
        json!({"b": {"newValue": 3, "oldValue": 2}, "c": {"newValue": 4}})
    );
    assert!(area.dirty);
    assert_eq!(
        Value::Object(area.remove(&json!("a"))),
        json!({"a": {"oldValue": 1}})
    );
    assert_eq!(area.bytes(&json!("b")), 2);
    assert_eq!(area.bytes(&Value::Null), 4);
    assert_eq!(area.clear().len(), 2);
    assert!(area.items.is_empty());
}
