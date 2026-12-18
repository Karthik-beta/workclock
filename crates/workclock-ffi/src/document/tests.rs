// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

use jiff::Timestamp;
use proptest::prelude::*;
use serde_json::{json, Value};
use workclock::CombinedSchedule;

use super::{Budget, Document, HolidayGroup, Object};
use crate::{parse_schedule, ParseError, ParsedSchedule, MAX_DOCUMENT_BYTES};

fn node() -> Value {
    json!({
        "type": "rules", "zone": "UTC",
        "workdays": [{"start": "09:00", "end": "17:00", "days": ["mon", "tue", "wed", "thu", "fri"]}]
    })
}

fn document(schedule: Value) -> Value {
    json!({"spec": 1, "schedule": schedule})
}

fn combined(left: Value, op: &str, right: Value) -> Value {
    json!({"type": "combined", "left": left, "op": op, "right": right})
}

fn build(document: &Value) -> Result<ParsedSchedule, ParseError> {
    parse_schedule(&serde_json::to_vec(document).unwrap())
}

fn fixture_node(fixture: &Value, name: &str) -> Value {
    if let Some(rule) = fixture["schedules"].get(name) {
        let mut rule = rule.clone();
        rule["type"] = json!("rules");
        rule
    } else {
        let operands = fixture["combined_schedules"][name].as_array().unwrap();
        combined(
            fixture_node(fixture, operands[0].as_str().unwrap()),
            operands[1].as_str().unwrap(),
            fixture_node(fixture, operands[2].as_str().unwrap()),
        )
    }
}

#[test]
fn fixture_schedules_build_as_expected() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/design_examples.json"
    ))
    .unwrap();
    for section in ["schedules", "combined_schedules"] {
        for name in fixture[section].as_object().unwrap().keys() {
            let document = document(fixture_node(&fixture, name));
            let result = build(&document);
            let expected = fixture["cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|case| case["schedule"] == name.as_str() && case["op"] == "build");
            match expected.and_then(|case| case["expect"]["error"].as_str()) {
                Some("no_working_time") => {
                    assert!(
                        matches!(
                            result,
                            Err(ParseError::Schedule(workclock::Error::NoWorkingTime))
                        ),
                        "{name}"
                    );
                }
                Some("unknown_zone") => {
                    assert!(
                        matches!(
                            result,
                            Err(ParseError::Schedule(workclock::Error::UnknownZone { .. }))
                        ),
                        "{name}"
                    );
                }
                Some(error) => panic!("unexpected fixture error: {error}"),
                None => {
                    assert_eq!(
                        matches!(
                            result.unwrap_or_else(|error| panic!("{name}: {error}")),
                            ParsedSchedule::Combined(_)
                        ),
                        section == "combined_schedules"
                    );
                }
            }
        }
    }
    for case in fixture["combinations"].as_array().unwrap() {
        if case["op"] == "between" {
            let name = case["schedule"].as_str().unwrap();
            let parsed =
                CombinedSchedule::from(build(&document(fixture_node(&fixture, name))).unwrap());
            let a: Timestamp = case["a"].as_str().unwrap().parse().unwrap();
            let b: Timestamp = case["b"].as_str().unwrap().parse().unwrap();
            assert_eq!(
                parsed.between(a, b).as_secs(),
                case["expect"]["seconds"].as_i64().unwrap(),
                "{}",
                case["id"]
            );
        }
    }
}

#[test]
fn fixture_recurring_holidays_expand_as_expected() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/design_examples.json"
    ))
    .unwrap();
    for entry in fixture["expansions"].as_array().unwrap() {
        let mut group = entry.as_object().unwrap().clone();
        let id = group.remove("id").unwrap();
        let expect = group.remove("expect").unwrap();
        group.remove("upstream_issue");
        let mut with_holidays = node();
        with_holidays["holiday_rules"] = json!([group]);
        let document = document(with_holidays);
        let result = build(&document);
        if expect.get("error").is_some() {
            assert!(
                matches!(
                    result,
                    Err(ParseError::Schedule(
                        workclock::Error::InvalidHolidayRule { .. }
                    ))
                ),
                "{id}"
            );
        } else {
            result.unwrap_or_else(|error| panic!("{id}: {error}"));
            let Object(group): Object<HolidayGroup> =
                serde_json::from_value(Value::Object(group)).unwrap();
            let dates: Vec<_> = group
                .build(&mut Budget {
                    nodes: 1,
                    rules: 128,
                    dates: 8192,
                })
                .unwrap()
                .dates()
                .map(|date| date.to_string())
                .collect();
            assert_eq!(json!(dates), expect["dates"], "{id}");
        }
    }
}

#[test]
fn json_structure_is_strict() {
    for bytes in [
        &b""[..],
        b"\xff",
        br#"{"spec":1,"schedule":{"type":"rules","zone":"UTC"}} {}"#,
        br#"[1,{"type":"rules","zone":"UTC"}]"#,
        br#"{"spec":1,"spec":1,"schedule":{"type":"rules","zone":"UTC"}}"#,
        br#"{"spec":1,"schedule":{"type":"rules","zone":"UTC","zone":"UTC"}}"#,
        br#"{"spec":1,"schedule":{"type":"rules","zone":"UTC","workdays":[["09:00","17:00",["mon"],null]]}}"#,
        br#"{"spec":1,"schedule":{"type":"rules","zone":"UTC","workdays":[{"start":"09:00","start":"09:00","end":"17:00","days":["mon"]}]}}"#,
        br#"{"spec":1,"schedule":{"type":"rules","zone":"UTC","holidays":[{"dates":[],"dates":[]}]}}"#,
        br#"{"spec":1,"schedule":{"type":"rules","zone":"UTC","holiday_rules":[{"years":[2026,2026],"holidays":[{"type":"fixed","month":1,"month":2,"day":1}]}]}}"#,
    ] {
        assert!(matches!(parse_schedule(bytes), Err(ParseError::Json(_))), "{bytes:?}");
    }
}

#[test]
fn parser_rejects_invalid_shapes() {
    let valid = document(node());
    for (pointer, value) in [
        ("/schedule/workdays/0/start", json!("9:00")),
        ("/schedule/workdays/0/start", json!("09:00\n")),
        ("/schedule/workdays/0/start", json!("09:00+00:00")),
        ("/schedule/workdays/0/start", json!("09:00:60")),
        ("/schedule/workdays/0/start", json!("09:00:00.1234567890")),
        ("/schedule/workdays/0/days", json!(["monday"])),
        ("/schedule/workdays/0/days", json!(vec!["mon"; 8])),
        (
            "/schedule/workdays/0",
            json!(["09:00", "17:00", ["mon"], null]),
        ),
        (
            "/schedule",
            json!({"type": "rules", "zone": "UTC", "workday": []}),
        ),
        ("/schedule", combined(node(), "xor", node())),
        (
            "/schedule",
            json!({"type": "combined", "left": node(), "op": "union"}),
        ),
        ("/spec", json!(2)),
    ] {
        let mut document = valid.clone();
        *document.pointer_mut(pointer).unwrap() = value;
        assert!(build(&document).is_err(), "{document}");
    }
    let mut rules = node();
    rules["holiday_rules"] = json!([{
        "years": [2026, 2026], "holidays": [{"type": "fixed", "month": 1, "day": 1, "offset": 0}]
    }]);
    let wrong_variant_field = document(rules);
    assert!(build(&wrong_variant_field)
        .unwrap_err()
        .to_string()
        .contains("offset"));
    assert!(matches!(
        build(&json!({"spec": 2, "schedule": node()})),
        Err(ParseError::UnsupportedVersion(2))
    ));
}

#[test]
fn date_ranges_accept_the_final_date_and_reject_invalid_dates() {
    let mut rules = node();
    rules["holidays"] =
        json!([{"ranges": [["9999-12-30", "9999-12-31"]], "dates": ["-000001-12-31"]}]);
    assert!(build(&document(rules.clone())).is_ok());
    rules["holidays"][0]["ranges"] = json!([["2026-01-02", "2026-01-01"]]);
    assert!(build(&document(rules.clone()))
        .unwrap_err()
        .to_string()
        .contains("after its end"));
    rules["holidays"][0]["dates"] = json!(["2026-02-29"]);
    assert!(build(&document(rules))
        .unwrap_err()
        .to_string()
        .contains("calendar date"));
}

fn balanced_tree(levels: usize) -> Value {
    if levels == 1 {
        return node();
    }
    combined(
        balanced_tree(levels - 1),
        "union",
        balanced_tree(levels - 1),
    )
}

#[test]
fn limits_apply_across_the_document_and_before_expansion() {
    let mut bytes = serde_json::to_vec(&document(node())).unwrap();
    bytes.resize(MAX_DOCUMENT_BYTES, b' ');
    assert!(parse_schedule(&bytes).is_ok());
    bytes.push(b' ');
    assert!(
        matches!(parse_schedule(&bytes), Err(ParseError::Limit(message)) if message.contains("65536 bytes"))
    );

    let mut tree = node();
    for _ in 0..7 {
        tree = combined(tree, "union", node());
    }
    assert!(build(&document(tree.clone())).is_ok());
    assert!(
        matches!(build(&document(combined(tree, "union", node()))), Err(ParseError::Limit(message)) if message.contains("8 levels"))
    );
    let tree = balanced_tree(5);
    assert!(build(&document(tree.clone())).is_ok());
    assert!(
        matches!(build(&document(combined(tree, "union", node()))), Err(ParseError::Limit(message)) if message.contains("31 nodes"))
    );

    let mut rules = node();
    let workday = rules["workdays"][0].clone();
    rules["workdays"] = json!(vec![workday; 64]);
    assert!(build(&document(combined(rules.clone(), "union", rules.clone()))).is_ok());
    assert!(
        matches!(build(&document(combined(rules.clone(), "union", combined(rules, "union", node())))), Err(ParseError::Limit(message)) if message.contains("128 rules"))
    );

    let mut rules = node();
    rules["holidays"] = json!([{"ranges": [["2000-01-01", "2011-03-19"]]}]);
    assert!(build(&document(combined(rules.clone(), "union", rules.clone()))).is_ok());
    rules["holidays"][0]["dates"] = json!(["2000-01-01"]);
    assert!(
        matches!(build(&document(combined(rules.clone(), "union", rules))), Err(ParseError::Limit(message)) if message.contains("8192 date entries"))
    );

    let mut rules = node();
    rules["holiday_rules"] =
        json!([{"years": [2000, 2127], "holidays": [{"type": "fixed", "month": 1, "day": 1}]}]);
    assert!(build(&document(rules.clone())).is_ok());
    rules["holiday_rules"][0]["years"][1] = json!(2128);
    assert!(
        matches!(build(&document(rules.clone())), Err(ParseError::Limit(message)) if message.contains("128 years"))
    );
    rules["holiday_rules"][0]["years"][1] = json!(2127);
    rules["holiday_rules"][0]["holidays"] =
        json!(vec![json!({"type": "fixed", "month": 1, "day": 1}); 64]);
    assert!(
        matches!(build(&document(rules)), Err(ParseError::Limit(message)) if message.contains("8192 date entries"))
    );
}

proptest! {
    #[test]
    fn schedule_wire_round_trip_preserves_working_time(
        start in 0..23,
        end in 1..24,
        op in prop::sample::select(vec!["intersect", "union", "minus"]),
        combined_node in any::<bool>(),
        nanos in 0..1_000_000_000,
    ) {
        let mut rules = node();
        rules["workdays"][0]["start"] = json!(format!("{start:02}:00:00.{nanos:09}"));
        rules["workdays"][0]["end"] = json!(format!("{end:02}:00"));
        rules["holidays"] = json!([{"dates": ["2026-01-06"]}]);
        if combined_node {
            rules = combined(node(), op, rules);
        }
        let original = serde_json::to_vec(&document(rules)).unwrap();
        let wire: Object<Document> = serde_json::from_slice(&original).unwrap();
        let encoded = serde_json::to_vec(&wire).unwrap();
        let again: Object<Document> = serde_json::from_slice(&encoded).unwrap();
        prop_assert_eq!(&encoded, &serde_json::to_vec(&again).unwrap());
        let a: Timestamp = "2026-01-05T00:00:00Z".parse().unwrap();
        let b: Timestamp = "2026-01-12T00:00:00Z".parse().unwrap();
        let original = CombinedSchedule::from(parse_schedule(&original).unwrap());
        let decoded = CombinedSchedule::from(parse_schedule(&encoded).unwrap());
        prop_assert!(original.periods(a, b).eq(decoded.periods(a, b)));
    }
}
