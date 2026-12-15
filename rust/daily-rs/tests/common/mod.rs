//! Checks that the daily-rs types read Daily Core's JSON without losing
//! fields.

#![allow(dead_code)]

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// The paths of the fields in `original` that are missing in `round_trip`.
/// `null`, empty arrays and empty objects count as missing.
pub fn dropped_fields(original: &Value, round_trip: &Value, path: &str, dropped: &mut Vec<String>) {
    match (original, round_trip) {
        (Value::Object(original), Value::Object(round_trip)) => {
            for (key, value) in original {
                if is_empty(value) {
                    continue;
                }
                let path = format!("{path}.{key}");
                match round_trip.get(key) {
                    Some(other) => dropped_fields(value, other, &path, dropped),
                    None => dropped.push(path),
                }
            }
        }
        (Value::Array(original), Value::Array(round_trip)) => {
            for (i, (value, other)) in original.iter().zip(round_trip).enumerate() {
                dropped_fields(value, other, &format!("{path}[{i}]"), dropped);
            }
        }
        _ => {}
    }
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Array(array) => array.is_empty(),
        Value::Object(map) => map.values().all(is_empty),
        _ => false,
    }
}

pub fn check<T: Serialize + DeserializeOwned>(name: &str, json: &Value) -> T {
    let typed: T = serde_json::from_value(json.clone())
        .unwrap_or_else(|err| panic!("{name}: can't read {json}: {err}"));
    let round_trip = serde_json::to_value(&typed).unwrap();
    let mut dropped = Vec::new();
    dropped_fields(json, &round_trip, "", &mut dropped);
    assert!(dropped.is_empty(), "{name}: daily-rs drops {dropped:?}");
    typed
}
