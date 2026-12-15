//! Reads the JSON Daily Core sends into the daily-rs types, and checks that no
//! field is lost: serializing the types back must keep every field.
//!
//! `fixtures/` holds JSON captured from real calls (`events.jsonl` and the
//! getters), plus events a test call can't produce, written from Daily Core's
//! definitions (`events-written.jsonl`). When Daily Core adds a field, capture
//! the JSON again and this test names the fields daily-rs doesn't know.

use std::collections::HashMap;

use daily::Event;
use daily::types::{
    CallConfig, InputSettings, JoinData, NetworkStats, Participant, ParticipantCounts,
    PublishingSettings, SubscriptionMediaSettings, SubscriptionSettings,
};
use serde_json::Value;

mod common;

use common::{check, dropped_fields};

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    let json = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{path}: {err}"));
    serde_json::from_str(&json).unwrap()
}

fn events(name: &str) -> Vec<Value> {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("{path}: {err}"))
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn captured_events() {
    for json in events("events.jsonl") {
        let event: Event = check(json["action"].as_str().unwrap(), &json);
        assert!(!matches!(event, Event::Other { .. }));
    }
}

#[test]
fn written_events() {
    for json in events("events-written.jsonl") {
        check::<Event>(json["action"].as_str().unwrap(), &json);
    }
}

#[test]
fn getters() {
    let join: JoinData = check("join", &fixture("join.json"));
    assert!(join.participants.contains_key("local"));
    check::<CallConfig>("call_config", &fixture("call_config.json"));
    check::<HashMap<String, Participant>>("participants", &fixture("participants.json"));
    check::<ParticipantCounts>("participant_counts", &fixture("participant_counts.json"));
    check::<InputSettings>("inputs", &fixture("inputs.json"));
    check::<PublishingSettings>("publishing", &fixture("publishing.json"));
    check::<HashMap<String, SubscriptionSettings>>("subscriptions", &fixture("subscriptions.json"));
    check::<HashMap<String, SubscriptionMediaSettings>>(
        "subscription_profiles",
        &fixture("subscription_profiles.json"),
    );
    check::<NetworkStats>("network_stats", &fixture("network_stats.json"));
}

#[test]
fn dropped_fields_are_reported() {
    let json = serde_json::json!({"present": 1, "hidden": 0, "somethingNew": true});
    let counts: ParticipantCounts = serde_json::from_value(json.clone()).unwrap();
    let mut dropped = Vec::new();
    dropped_fields(
        &json,
        &serde_json::to_value(counts).unwrap(),
        "",
        &mut dropped,
    );
    assert_eq!(dropped, [".somethingNew"]);
}
