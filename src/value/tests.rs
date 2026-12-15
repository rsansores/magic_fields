use serde_json::{json, Value as Json};
use time::macros::{date, datetime};
use uuid::Uuid;

use super::*;

const ID: Uuid = Uuid::from_u128(0x0193_a4b2_7c00_7000_8000_0000_0000_0001);

/// One value of every type, as JSON writes it: what an API carries, and
/// what the Vue package's contract reads.
fn every() -> Vec<(Value, Json)> {
    vec![
        (
            Value::Text("ABC-123".into()),
            json!({"type": "text", "value": "ABC-123"}),
        ),
        (
            Value::Integer(-42),
            json!({"type": "integer", "value": -42}),
        ),
        (
            Value::Decimal("12.50".parse().unwrap()),
            json!({"type": "decimal", "value": "12.50"}),
        ),
        (
            Value::Boolean(true),
            json!({"type": "boolean", "value": true}),
        ),
        (
            Value::Date(date!(2026 - 12 - 15)),
            json!({"type": "date", "value": "2026-12-15"}),
        ),
        (
            Value::DateTime(datetime!(2026-12-15 09:30:00.000_001 -6)),
            json!({"type": "datetime", "value": "2026-12-15T09:30:00.000001-06:00"}),
        ),
        (
            Value::Email("ana@example.com".into()),
            json!({"type": "email", "value": "ana@example.com"}),
        ),
        (
            Value::Phone("+52 (999) 123-4567".into()),
            json!({"type": "phone", "value": "+52 (999) 123-4567"}),
        ),
        (Value::Choice(ID), json!({"type": "choice", "value": ID})),
        (
            Value::MultiChoice(vec![ID, Uuid::nil()]),
            json!({"type": "multi_choice", "value": [ID, Uuid::nil()]}),
        ),
        (
            Value::Reference(Reference::new("user", ID)),
            json!({"type": "reference", "value": {"kind": "user", "id": ID}}),
        ),
    ]
}

#[test]
fn every_type_is_written_and_read_as_documented() {
    for (value, written) in every() {
        assert_eq!(serde_json::to_value(&value).unwrap(), written, "{value:?}");
        assert_eq!(serde_json::from_value::<Value>(written).unwrap(), value);
    }
}

#[test]
fn the_tag_is_the_field_type() {
    for (value, written) in every() {
        assert_eq!(written["type"], value.field_type().as_str());
        assert_eq!(
            serde_json::to_value(value.field_type()).unwrap(),
            written["type"]
        );
    }
}

/// `src/snapshots/values.json`: every type's JSON, which the Vue package's
/// contract tests read. `UPDATE_SNAPSHOTS=1` writes it anew.
#[test]
fn the_snapshot_of_the_values_is_what_the_crate_writes() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/snapshots/values.json");
    let written: Vec<Json> = every()
        .into_iter()
        .map(|(v, _)| serde_json::to_value(v).unwrap())
        .collect();
    let text = serde_json::to_string_pretty(&written).unwrap() + "\n";
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(path, &text).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        text,
        "UPDATE_SNAPSHOTS=1 writes it anew"
    );
}

#[test]
fn a_decimal_is_digits_and_nothing_else() {
    for refused in [
        "", "-", "1.", ".5", "+1", "1e3", " 1", "1,5", "1.2.3", "0x10", "١",
    ] {
        let json = json!({"type": "decimal", "value": refused});
        assert!(
            serde_json::from_value::<Value>(json).is_err(),
            "{refused:?}"
        );
    }
    let json = json!({"type": "decimal", "value": 12.5});
    assert!(
        serde_json::from_value::<Value>(json).is_err(),
        "a JSON number loses digits"
    );
    let longest = format!("-{}.{}", "9".repeat(14), "9".repeat(14));
    assert_eq!(longest.len(), 30);
    assert!(serde_json::from_value::<Value>(json!({"type": "decimal", "value": longest})).is_ok());
    let longer = format!("{longest}9");
    assert!(serde_json::from_value::<Value>(json!({"type": "decimal", "value": longer})).is_err());
    let v: Value = serde_json::from_value(json!({"type": "decimal", "value": "-0.010"})).unwrap();
    assert_eq!(
        serde_json::to_value(v).unwrap()["value"],
        "-0.010",
        "the scale is kept"
    );
}

#[test]
fn a_date_is_a_calendar_day() {
    for refused in [
        "2026-13-01",
        "2026-02-30",
        "15/12/2026",
        "2026-12-15T00:00:00Z",
        "",
    ] {
        let json = json!({"type": "date", "value": refused});
        assert!(
            serde_json::from_value::<Value>(json).is_err(),
            "{refused:?}"
        );
    }
}

#[test]
fn a_moment_carries_its_offset() {
    let json = json!({"type": "datetime", "value": "2026-12-15T09:30:00"});
    assert!(serde_json::from_value::<Value>(json).is_err());
    let utc: Value =
        serde_json::from_value(json!({"type": "datetime", "value": "2026-12-15T15:30:00Z"}))
            .unwrap();
    let local: Value =
        serde_json::from_value(json!({"type": "datetime", "value": "2026-12-15T09:30:00-06:00"}))
            .unwrap();
    assert_eq!(utc, local, "the same moment");
}

#[test]
fn an_unknown_type_or_a_value_of_another_is_refused() {
    for json in [
        json!({"type": "money", "value": "1"}),
        json!({"type": "integer", "value": "1"}),
        json!({"type": "integer", "value": 1.5}),
        json!({"type": "boolean", "value": "true"}),
        json!({"type": "choice", "value": "not-a-uuid"}),
        json!({"type": "reference", "value": ID}),
        json!({"value": "untagged"}),
    ] {
        assert!(
            serde_json::from_value::<Value>(json.clone()).is_err(),
            "{json}"
        );
    }
}
