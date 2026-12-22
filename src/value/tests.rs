use serde_json::{json, Value as Json};
use time::macros::{date, datetime};
use uuid::Uuid;

use super::*;

const ID: Uuid = Uuid::from_u128(0x0193_a4b2_7c00_7000_8000_0000_0000_0001);

/// One value of every type, as JSON writes it: what an API carries.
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
        (
            Value::MultiReference(vec![
                Reference::new("file", ID),
                Reference::new("file", Uuid::nil()),
            ]),
            json!({"type": "multi_reference", "value": [
                {"kind": "file", "id": ID},
                {"kind": "file", "id": Uuid::nil()},
            ]}),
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

/// `text` read as a value of `field_type`, `Err` for no value of it.
fn read(field_type: FieldType, text: &str) -> Result<Option<Value>, Unreadable> {
    Value::from_text(field_type, text)
}

#[test]
fn a_blank_text_is_no_value_and_a_text_is_kept_as_typed() {
    for blank in ["", " ", "\t\n", "\u{A0}\u{FEFF}\u{3000}"] {
        for t in [
            FieldType::Text,
            FieldType::Integer,
            FieldType::Date,
            FieldType::Email,
        ] {
            assert_eq!(read(t, blank), Ok(None), "{t} {blank:?}");
        }
    }
    assert_eq!(
        read(FieldType::Text, "  a b "),
        Ok(Some(Value::Text("  a b ".into())))
    );
    assert_eq!(
        read(FieldType::Email, " ana@example.com\n"),
        Ok(Some(Value::Email("ana@example.com".into())))
    );
    assert_eq!(
        read(FieldType::Phone, "\u{FEFF}555 1234"),
        Ok(Some(Value::Phone("555 1234".into()))),
        "JavaScript trims a byte-order mark"
    );
    assert_eq!(
        read(FieldType::Phone, "\u{85}555"),
        Ok(Some(Value::Phone("\u{85}555".into()))),
        "and not a next line, which Rust's trim would"
    );
}

#[test]
fn a_whole_number_is_digits_within_the_largest() {
    assert_eq!(
        read(FieldType::Integer, " -42 "),
        Ok(Some(Value::Integer(-42)))
    );
    assert_eq!(read(FieldType::Integer, "007"), Ok(Some(Value::Integer(7))));
    assert_eq!(
        read(FieldType::Integer, &MAX_INTEGER.to_string()),
        Ok(Some(Value::Integer(MAX_INTEGER)))
    );
    assert_eq!(
        read(FieldType::Integer, &(-MAX_INTEGER).to_string()),
        Ok(Some(Value::Integer(-MAX_INTEGER)))
    );
    for unread in [
        "+1",
        "1.5",
        "1e3",
        "-",
        "1 2",
        "٣",
        "9007199254740992",
        "-9007199254740992",
        "99999999999999999999",
    ] {
        assert_eq!(
            read(FieldType::Integer, unread),
            Err(Unreadable {
                field_type: FieldType::Integer
            }),
            "{unread:?}"
        );
    }
}

#[test]
fn a_decimal_is_written_as_json_writes_one() {
    assert_eq!(
        read(FieldType::Decimal, "-12.50"),
        Ok(Some(Value::Decimal("-12.50".parse().unwrap())))
    );
    for unread in ["+1", "1.", ".5", "1e3", "1,5", &"1".repeat(31)] {
        assert!(read(FieldType::Decimal, unread).is_err(), "{unread:?}");
    }
}

#[test]
fn a_date_is_a_day_of_the_calendar_in_four_digits() {
    assert_eq!(
        read(FieldType::Date, "2028-02-29"),
        Ok(Some(Value::Date(date!(2028 - 02 - 29))))
    );
    assert_eq!(
        read(FieldType::Date, "0000-01-01"),
        Ok(Some(Value::Date(date!(0000 - 01 - 01))))
    );
    for unread in [
        "2026-02-29",
        "2026-13-01",
        "2026-00-10",
        "2026-1-5",
        "-0001-01-01",
        "12026-01-01",
        "2026/01/01",
        "2026-01-01T00:00:00Z",
    ] {
        assert!(read(FieldType::Date, unread).is_err(), "{unread:?}");
    }
}

#[test]
fn a_moment_is_rfc_3339_with_its_offset() {
    let moment = |text: &str| match read(FieldType::DateTime, text) {
        Ok(Some(Value::DateTime(t))) => t,
        other => panic!("{text:?}: {other:?}"),
    };
    assert_eq!(
        moment("2026-12-15T09:30:00-06:00"),
        datetime!(2026-12-15 15:30:00 UTC)
    );
    assert_eq!(
        moment("2026-12-15t15:30:00.000001z"),
        datetime!(2026-12-15 15:30:00.000_001 UTC)
    );
    assert_eq!(
        moment("2026-12-15T15:30:00.123456789Z").nanosecond(),
        123_456_789,
        "read to the nanosecond, for the field to refuse"
    );
    for unread in [
        "2026-12-15T09:30:00",
        "2026-12-15 09:30:00Z",
        "2026-12-15T24:00:00Z",
        "2026-12-15T09:60:00Z",
        "2026-12-15T09:30:60Z",
        "2026-12-15T09:30:00.1234567890Z",
        "2026-12-15T09:30:00+24:00",
        "2026-12-15T09:30:00+05:60",
        "2026-12-15T09:30:00+0500",
        "2026-02-30T09:30:00Z",
        "2026-12-15T09:30Z",
    ] {
        assert!(read(FieldType::DateTime, unread).is_err(), "{unread:?}");
    }
}

#[test]
fn a_type_entered_otherwise_reads_no_text() {
    for t in [
        FieldType::Boolean,
        FieldType::Choice,
        FieldType::MultiChoice,
        FieldType::Reference,
        FieldType::MultiReference,
    ] {
        for text in ["", "true", "00000000-0000-0000-0000-000000000000"] {
            assert_eq!(
                read(t, text),
                Err(Unreadable { field_type: t }),
                "{t} {text:?}"
            );
        }
    }
}
