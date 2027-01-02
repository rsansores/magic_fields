use rust_decimal::Decimal;
use time::macros::{date, datetime};
use uuid::Uuid;

use super::*;
use crate::Reference;

const A: Uuid = Uuid::from_u128(1);
const B: Uuid = Uuid::from_u128(2);
const OLD: Uuid = Uuid::from_u128(3);

fn field(rules: Rules) -> Field {
    Field::new(Uuid::nil(), "the_key", rules)
}

/// The rule `value` breaks, held to name the field.
fn broken(field: &Field, value: Value) -> Rule {
    let refused = field.validate(Some(&value), None).expect_err("refused");
    assert_eq!(refused.field(), "the_key");
    refused.rule().clone()
}

fn ok(field: &Field, value: Value) {
    field.validate(Some(&value), None).expect("accepted");
}

fn text(s: &str) -> Value {
    Value::Text(s.into())
}

fn dec(s: &str) -> Value {
    Value::Decimal(s.parse().unwrap())
}

#[test]
fn a_required_field_refuses_no_value_and_another_takes_it() {
    let f = field(Rules::Boolean).required(true);
    assert_eq!(f.validate(None, None).unwrap_err().rule(), &Rule::Required);
    assert_eq!(f.validate(None, None).unwrap_err().field(), "the_key");
    assert!(field(Rules::Boolean).validate(None, None).is_ok());
    assert!(f.is_required() && !field(Rules::Boolean).is_required());
}

#[test]
fn a_value_of_another_type_is_refused_by_both_types() {
    let f = field(Rules::integer());
    assert_eq!(
        broken(&f, text("1")),
        Rule::WrongType {
            expected: FieldType::Integer,
            got: FieldType::Text
        }
    );
    assert_eq!(
        broken(&field(Rules::Email), text("a@b.c")),
        Rule::WrongType {
            expected: FieldType::Email,
            got: FieldType::Text
        }
    );
    assert_eq!(
        broken(
            &field(Rules::choice([Choice::new(A)])),
            Value::MultiChoice(vec![A])
        ),
        Rule::WrongType {
            expected: FieldType::Choice,
            got: FieldType::MultiChoice
        }
    );
}

#[test]
fn a_text_is_held_to_its_lengths_at_their_boundaries() {
    let f = field(Rules::Text {
        min_length: Some(2),
        max_length: Some(4),
        pattern: None,
    });
    assert_eq!(broken(&f, text("a")), Rule::TooShort { min: 2 });
    ok(&f, text("ab"));
    ok(&f, text("abcd"));
    assert_eq!(broken(&f, text("abcde")), Rule::TooLong { max: 4 });
    ok(&f, text("ñáéí"));
    assert_eq!(
        broken(&f, text("")),
        Rule::Empty,
        "no value is none, not an empty text"
    );
}

#[test]
fn no_text_is_longer_than_the_crates_limit() {
    let f = field(Rules::Text {
        min_length: None,
        max_length: None,
        pattern: None,
    });
    ok(&f, text(&"x".repeat(MAX_TEXT)));
    assert_eq!(
        broken(&f, text(&"x".repeat(MAX_TEXT + 1))),
        Rule::TooLong {
            max: MAX_TEXT as u32
        }
    );
    let f = field(Rules::text(10_000));
    assert_eq!(
        broken(&f, text(&"x".repeat(MAX_TEXT + 1))),
        Rule::TooLong {
            max: MAX_TEXT as u32
        }
    );
}

#[test]
fn a_text_matches_its_pattern() {
    let pattern = Pattern::new("^[A-Z]{3}-[0-9]{3}$").unwrap();
    let f = field(Rules::Text {
        min_length: None,
        max_length: Some(10),
        pattern: Some(pattern),
    });
    ok(&f, text("ABC-123"));
    assert_eq!(broken(&f, text("abc-123")), Rule::Pattern);
    let unanchored = Pattern::new("[0-9]").unwrap();
    let f = field(Rules::Text {
        min_length: None,
        max_length: Some(10),
        pattern: Some(unanchored),
    });
    ok(&f, text("a1b"));
}

#[test]
fn a_pattern_is_bounded() {
    assert_eq!(
        Pattern::new(&"a".repeat(MAX_PATTERN + 1)).unwrap_err(),
        PatternError::TooLong
    );
    assert!(Pattern::new(&"a".repeat(MAX_PATTERN)).is_ok());
    assert_eq!(
        Pattern::new(r"\w{1000}\w{1000}").unwrap_err(),
        PatternError::TooBig
    );
    assert!(matches!(
        Pattern::new("(").unwrap_err(),
        PatternError::Syntax(_)
    ));
    assert!(serde_json::from_str::<Pattern>(r#""a\u0000""#).is_err());
    assert_eq!(Pattern::new("a+").unwrap(), Pattern::new("a+").unwrap());
}

/// The most options are no problem; more are one, and the field reads from
/// its JSON and takes their values as before.
#[test]
fn a_field_of_more_options_than_the_most_is_read_and_checks_its_values() {
    let offering = |n: usize| {
        let options = (1..=n as u128).map(|id| Choice::new(Uuid::from_u128(id)));
        Field::new(Uuid::nil(), "town", Rules::choice(options))
    };
    assert!(offering(MAX_OPTIONS).problems().is_empty());
    let over = offering(MAX_OPTIONS + 1);
    assert_eq!(over.problems().len(), 1);
    let read: Field = serde_json::from_value(serde_json::to_value(&over).unwrap()).unwrap();
    assert_eq!(read, over);
    let last = Value::Choice(Uuid::from_u128(MAX_OPTIONS as u128 + 1));
    assert_eq!(read.validate(Some(&last), None), Ok(()));
}

#[test]
fn an_integer_is_held_to_its_range_and_the_crates() {
    let f = field(Rules::Integer {
        min: Some(1),
        max: Some(10),
    });
    assert_eq!(
        broken(&f, Value::Integer(0)),
        Rule::TooSmall {
            min: Value::Integer(1)
        }
    );
    ok(&f, Value::Integer(1));
    ok(&f, Value::Integer(10));
    assert_eq!(
        broken(&f, Value::Integer(11)),
        Rule::TooLarge {
            max: Value::Integer(10)
        }
    );

    let any = field(Rules::integer());
    ok(&any, Value::Integer(MAX_INTEGER));
    ok(&any, Value::Integer(-MAX_INTEGER));
    assert_eq!(
        broken(&any, Value::Integer(MAX_INTEGER + 1)),
        Rule::TooLarge {
            max: Value::Integer(MAX_INTEGER)
        }
    );
    assert_eq!(
        broken(&any, Value::Integer(i64::MIN)),
        Rule::TooSmall {
            min: Value::Integer(-MAX_INTEGER)
        }
    );
    let wide = field(Rules::Integer {
        min: Some(i64::MIN),
        max: Some(i64::MAX),
    });
    assert_eq!(
        broken(&wide, Value::Integer(MAX_INTEGER + 1)),
        Rule::TooLarge {
            max: Value::Integer(MAX_INTEGER)
        }
    );
}

#[test]
fn a_decimal_is_held_to_its_range_and_scale() {
    let f = field(Rules::Decimal {
        min: Some(Decimal::ZERO),
        max: Some("99.99".parse().unwrap()),
        scale: Some(2),
    });
    assert_eq!(broken(&f, dec("-0.01")), Rule::TooSmall { min: dec("0") });
    ok(&f, dec("0"));
    ok(&f, dec("99.99"));
    assert_eq!(broken(&f, dec("100")), Rule::TooLarge { max: dec("99.99") });
    ok(&f, dec("1.50"));
    ok(&f, dec("1.5000"));
    assert_eq!(broken(&f, dec("1.505")), Rule::TooManyDecimals { scale: 2 });
    ok(&field(Rules::decimal()), dec("-123456789.123456789"));
}

#[test]
fn a_date_and_a_moment_are_held_to_their_range() {
    let f = field(Rules::Date {
        min: Some(date!(2026 - 01 - 01)),
        max: Some(date!(2026 - 12 - 31)),
    });
    assert_eq!(
        broken(&f, Value::Date(date!(2025 - 12 - 31))),
        Rule::TooSmall {
            min: Value::Date(date!(2026 - 01 - 01))
        }
    );
    ok(&f, Value::Date(date!(2026 - 01 - 01)));
    ok(&f, Value::Date(date!(2026 - 12 - 31)));
    assert!(matches!(
        broken(&f, Value::Date(date!(2027 - 01 - 01))),
        Rule::TooLarge { .. }
    ));

    let start = datetime!(2026-12-15 09:00 UTC);
    let f = field(Rules::DateTime {
        min: Some(start),
        max: None,
    });
    ok(&f, Value::DateTime(start));
    ok(&f, Value::DateTime(datetime!(2026-12-15 03:00 -6)));
    assert!(matches!(
        broken(
            &f,
            Value::DateTime(datetime!(2026-12-15 08:59:59.999_999 UTC))
        ),
        Rule::TooSmall { .. }
    ));
}

#[test]
fn a_moment_is_kept_to_the_microsecond() {
    let f = field(Rules::DateTime {
        min: None,
        max: None,
    });
    ok(
        &f,
        Value::DateTime(datetime!(2026-12-15 09:00:00.000_001 UTC)),
    );
    assert_eq!(
        broken(
            &f,
            Value::DateTime(datetime!(2026-12-15 09:00:00.000_000_1 UTC))
        ),
        Rule::TooPrecise
    );
}

#[test]
fn an_email_looks_like_one() {
    let f = field(Rules::Email);
    ok(&f, Value::Email("ana@example.com".into()));
    ok(&f, Value::Email("a.b+c@sub.example.mx".into()));
    for refused in [
        "ana",
        "@example.com",
        "ana@example",
        "ana @example.com",
        "ana@exa mple.com",
    ] {
        assert_eq!(
            broken(&f, Value::Email(refused.into())),
            Rule::NotEmail,
            "{refused}"
        );
    }
    let longest = format!("{}@example.com", "a".repeat(MAX_EMAIL - 12));
    ok(&f, Value::Email(longest.clone()));
    assert_eq!(
        broken(&f, Value::Email(format!("a{longest}"))),
        Rule::TooLong {
            max: MAX_EMAIL as u32
        }
    );
    assert_eq!(broken(&f, Value::Email(String::new())), Rule::Empty);
}

#[test]
fn a_phone_has_seven_to_fifteen_digits() {
    let f = field(Rules::Phone);
    ok(&f, Value::Phone("1234567".into()));
    ok(&f, Value::Phone("+52 (999) 123-4567".into()));
    ok(&f, Value::Phone("123456789012345".into()));
    assert_eq!(broken(&f, Value::Phone("123456".into())), Rule::NotPhone);
    assert_eq!(
        broken(&f, Value::Phone("1234567890123456".into())),
        Rule::NotPhone
    );
    assert_eq!(
        broken(&f, Value::Phone("555-CALL-NOW".into())),
        Rule::NotPhone
    );
    assert_eq!(
        broken(
            &f,
            Value::Phone(format!("{}1234567", " ".repeat(MAX_PHONE)))
        ),
        Rule::TooLong {
            max: MAX_PHONE as u32
        }
    );
}

#[test]
fn a_choice_is_one_of_the_fields_options_not_archived_unless_held() {
    let f = field(Rules::choice([Choice::new(A), Choice::archived(OLD)]));
    ok(&f, Value::Choice(A));
    assert_eq!(broken(&f, Value::Choice(B)), Rule::UnknownChoice { id: B });
    assert_eq!(
        broken(&f, Value::Choice(OLD)),
        Rule::ArchivedChoice { id: OLD }
    );
    assert!(f
        .validate(Some(&Value::Choice(OLD)), Some(&Value::Choice(OLD)))
        .is_ok());
    assert_eq!(
        f.validate(Some(&Value::Choice(OLD)), Some(&Value::Choice(A)))
            .unwrap_err()
            .rule(),
        &Rule::ArchivedChoice { id: OLD }
    );
}

#[test]
fn a_multiple_choice_is_some_of_the_options_each_once() {
    let options = [Choice::new(A), Choice::new(B), Choice::archived(OLD)];
    let f = field(Rules::MultiChoice {
        options: options.to_vec(),
        min: Some(2),
        max: Some(2),
    });
    ok(&f, Value::MultiChoice(vec![B, A]));
    assert_eq!(
        broken(&f, Value::MultiChoice(vec![A])),
        Rule::TooFewChoices { min: 2 }
    );
    assert_eq!(
        broken(&f, Value::MultiChoice(vec![A, B, A])),
        Rule::TooManyChoices { max: 2 }
    );
    assert_eq!(broken(&f, Value::MultiChoice(vec![])), Rule::Empty);

    let f = field(Rules::multi_choice(options));
    assert_eq!(
        broken(&f, Value::MultiChoice(vec![A, A])),
        Rule::RepeatedChoice { id: A }
    );
    assert_eq!(
        broken(&f, Value::MultiChoice(vec![A, Uuid::nil()])),
        Rule::UnknownChoice { id: Uuid::nil() }
    );
    assert_eq!(
        broken(&f, Value::MultiChoice(vec![A, OLD])),
        Rule::ArchivedChoice { id: OLD }
    );
    let held = Value::MultiChoice(vec![OLD]);
    assert!(f
        .validate(Some(&Value::MultiChoice(vec![A, OLD])), Some(&held))
        .is_ok());
}

#[test]
fn no_multiple_choice_holds_more_than_the_crates_limit() {
    let options: Vec<Choice> = (0..=MAX_CHOICES as u128)
        .map(|i| Choice::new(Uuid::from_u128(i + 10)))
        .collect();
    let ids: Vec<Uuid> = options.iter().map(Choice::id).collect();
    let f = field(Rules::MultiChoice {
        options,
        min: None,
        max: Some(1000),
    });
    ok(&f, Value::MultiChoice(ids[..MAX_CHOICES].to_vec()));
    assert_eq!(
        broken(&f, Value::MultiChoice(ids)),
        Rule::TooManyChoices {
            max: MAX_CHOICES as u32
        }
    );
}

#[test]
fn a_reference_is_of_the_fields_kind() {
    let f = field(Rules::reference("user"));
    ok(&f, Value::Reference(Reference::new("user", A)));
    assert_eq!(
        broken(&f, Value::Reference(Reference::new("file", A))),
        Rule::ReferenceKind {
            expected: "user".into()
        }
    );
}

#[test]
fn several_references_are_rows_of_the_fields_kind_each_once() {
    let files = |ids: &[Uuid]| {
        Value::MultiReference(ids.iter().map(|id| Reference::new("file", *id)).collect())
    };
    let f = field(Rules::MultiReference {
        kind: "file".into(),
        min: Some(2),
        max: Some(3),
    });
    ok(&f, files(&[B, A]));
    ok(&f, files(&[A, B, OLD]));
    assert_eq!(broken(&f, files(&[])), Rule::Empty);
    assert_eq!(broken(&f, files(&[A])), Rule::TooFewReferences { min: 2 });
    assert_eq!(
        broken(&f, files(&[A, B, OLD, Uuid::nil()])),
        Rule::TooManyReferences { max: 3 }
    );
    assert_eq!(
        broken(&f, files(&[A, A])),
        Rule::RepeatedReference { id: A }
    );
    assert_eq!(
        broken(
            &f,
            Value::MultiReference(vec![Reference::new("file", A), Reference::new("user", B)])
        ),
        Rule::ReferenceKind {
            expected: "file".into()
        }
    );
    assert_eq!(
        broken(&f, Value::Reference(Reference::new("file", A))),
        Rule::WrongType {
            expected: FieldType::MultiReference,
            got: FieldType::Reference,
        },
        "one reference is no list of them"
    );
}

#[test]
fn no_field_holds_more_references_than_the_crates_limit() {
    let ids: Vec<Uuid> = (0..=MAX_REFERENCES as u128).map(Uuid::from_u128).collect();
    let files = |ids: &[Uuid]| {
        Value::MultiReference(ids.iter().map(|id| Reference::new("file", *id)).collect())
    };
    let f = field(Rules::multi_reference("file", 1000));
    ok(&f, files(&ids[..MAX_REFERENCES]));
    assert_eq!(
        broken(&f, files(&ids)),
        Rule::TooManyReferences {
            max: MAX_REFERENCES as u32
        }
    );
    let unbounded = field(Rules::MultiReference {
        kind: "file".into(),
        min: None,
        max: None,
    });
    assert_eq!(
        broken(&unbounded, files(&ids)),
        Rule::TooManyReferences {
            max: MAX_REFERENCES as u32
        }
    );
}

#[test]
fn every_type_is_its_rules() {
    let all = [
        (Rules::text(1), FieldType::Text),
        (Rules::integer(), FieldType::Integer),
        (Rules::decimal(), FieldType::Decimal),
        (Rules::Boolean, FieldType::Boolean),
        (
            Rules::Date {
                min: None,
                max: None,
            },
            FieldType::Date,
        ),
        (
            Rules::DateTime {
                min: None,
                max: None,
            },
            FieldType::DateTime,
        ),
        (Rules::Email, FieldType::Email),
        (Rules::Phone, FieldType::Phone),
        (Rules::choice([]), FieldType::Choice),
        (Rules::multi_choice([]), FieldType::MultiChoice),
        (Rules::reference("user"), FieldType::Reference),
        (
            Rules::multi_reference("file", 10),
            FieldType::MultiReference,
        ),
    ];
    for (rules, t) in all {
        assert_eq!(field(rules).field_type(), t);
    }
}

#[test]
fn a_refusal_is_written_by_its_rule() {
    let refused = Refused::new(
        "size",
        Rule::TooLarge {
            max: Value::Integer(10),
        },
    );
    assert_eq!(
        serde_json::to_value(&refused).unwrap(),
        serde_json::json!({"field": "size", "rule": "too_large", "max": {"type": "integer", "value": 10}})
    );
    assert_eq!(refused.to_string(), "`size`: larger than the most allowed");
    let refused = Refused::new(
        "size",
        Rule::WrongType {
            expected: FieldType::Integer,
            got: FieldType::Text,
        },
    );
    assert_eq!(
        serde_json::to_value(&refused).unwrap(),
        serde_json::json!({"field": "size", "rule": "wrong_type", "expected": "integer", "got": "text"})
    );
}

#[test]
fn no_text_holds_a_nul_character() {
    let nul = Rule::NulCharacter;
    assert_eq!(broken(&field(Rules::text(10)), text("a\0b")), nul);
    assert_eq!(
        broken(&field(Rules::Email), Value::Email("a\0@b.c".into())),
        nul
    );
    assert_eq!(
        broken(&field(Rules::Phone), Value::Phone("555 1234\0".into())),
        nul
    );
    ok(&field(Rules::text(10)), text("a\u{1}b"));
}

#[test]
fn no_date_or_moment_is_outside_what_the_database_holds() {
    let since = field(Rules::Date {
        min: None,
        max: None,
    });
    ok(&since, Value::Date(crate::MIN_DATE));
    ok(&since, Value::Date(crate::MAX_DATE));
    assert_eq!(
        broken(&since, Value::Date(date!(-4713 - 11 - 23))),
        Rule::TooSmall {
            min: Value::Date(crate::MIN_DATE)
        }
    );
    assert_eq!(
        broken(&since, Value::Date(date!(-5000 - 01 - 01))),
        Rule::TooSmall {
            min: Value::Date(crate::MIN_DATE)
        }
    );
    let wide = field(Rules::Date {
        min: Some(date!(-9999 - 01 - 01)),
        max: None,
    });
    assert_eq!(
        broken(&wide, Value::Date(date!(-5000 - 01 - 01))),
        Rule::TooSmall {
            min: Value::Date(crate::MIN_DATE)
        },
        "a field's bound reaches no further than the crate's"
    );

    let seen = field(Rules::DateTime {
        min: None,
        max: None,
    });
    ok(&seen, Value::DateTime(crate::MIN_DATETIME));
    ok(&seen, Value::DateTime(crate::MAX_DATETIME));
    assert_eq!(
        broken(&seen, Value::DateTime(datetime!(0000-01-01 00:00 +01:00))),
        Rule::TooSmall {
            min: Value::DateTime(crate::MIN_DATETIME)
        }
    );
    assert_eq!(
        broken(
            &seen,
            Value::DateTime(datetime!(9999-12-31 23:59:59 -01:00))
        ),
        Rule::TooLarge {
            max: Value::DateTime(crate::MAX_DATETIME)
        }
    );
    let refusal = serde_json::to_value(
        field(Rules::DateTime {
            min: None,
            max: None,
        })
        .validate(
            Some(&Value::DateTime(datetime!(9999-12-31 23:59:59 -01:00))),
            None,
        )
        .unwrap_err(),
    )
    .unwrap();
    assert_eq!(refusal["max"]["value"], "9999-12-31T23:59:59.999999Z");
}

#[test]
fn an_email_and_a_phone_are_held_to_their_own_length() {
    let long = "a".repeat(crate::MAX_TEXT + 100);
    assert_eq!(
        broken(&field(Rules::Email), Value::Email(format!("{long}@b.c"))),
        Rule::TooLong {
            max: crate::MAX_EMAIL as u32
        }
    );
    assert_eq!(
        broken(&field(Rules::Phone), Value::Phone(format!("5551234{long}"))),
        Rule::TooLong {
            max: crate::MAX_PHONE as u32
        }
    );
}

/// The problems of `rules` under the key `key`, as `(setting, problem, max)`.
fn problems_of(key: &str, rules: Rules) -> Vec<(SettingName, ProblemName, Option<u32>)> {
    Field::new(Uuid::nil(), key, rules)
        .problems()
        .into_iter()
        .map(|p| (p.setting(), p.problem(), p.max()))
        .collect()
}

#[test]
fn a_key_is_a_lowercase_name() {
    use ProblemName::*;
    for (key, found) in [
        ("plate", vec![]),
        ("p2_x", vec![]),
        ("", vec![(SettingName::Key, NoKey, None)]),
        ("Plate", vec![(SettingName::Key, BadKey, None)]),
        ("2plate", vec![(SettingName::Key, BadKey, None)]),
        ("_plate", vec![(SettingName::Key, BadKey, None)]),
        ("pláte", vec![(SettingName::Key, BadKey, None)]),
    ] {
        assert_eq!(problems_of(key, Rules::Boolean), found, "{key:?}");
    }
}

#[test]
fn a_text_s_lengths_are_within_the_most_and_in_order() {
    use ProblemName::*;
    use SettingName::*;
    let text = |min_length, max_length| Rules::Text {
        min_length,
        max_length,
        pattern: None,
    };
    assert!(problems_of("k", text(Some(512), Some(512))).is_empty());
    assert_eq!(
        problems_of("k", text(Some(513), Some(600))),
        [
            (MinLength, TooLong, Some(512)),
            (MaxLength, TooLong, Some(512))
        ]
    );
    assert_eq!(
        problems_of("k", text(Some(600), Some(513))),
        [
            (MinLength, TooLong, Some(512)),
            (MaxLength, TooLong, Some(512)),
            (MinLength, MinAboveMax, None)
        ]
    );
    assert_eq!(
        problems_of("k", text(Some(4), Some(3))),
        [(MinLength, MinAboveMax, None)]
    );
}

#[test]
fn a_number_date_and_moment_have_their_least_no_more_than_their_most() {
    let above = vec![(SettingName::Min, ProblemName::MinAboveMax, None)];
    for (rules, found) in [
        (
            Rules::Integer {
                min: Some(2),
                max: Some(1),
            },
            above.clone(),
        ),
        (
            Rules::Integer {
                min: Some(1),
                max: Some(1),
            },
            vec![],
        ),
        (
            Rules::Decimal {
                min: Some(Decimal::new(1250, 2)),
                max: Some(Decimal::new(125, 1)),
                scale: None,
            },
            vec![],
        ),
        (
            Rules::Decimal {
                min: Some(Decimal::new(1251, 2)),
                max: Some(Decimal::new(125, 1)),
                scale: None,
            },
            above.clone(),
        ),
        (
            Rules::Date {
                min: Some(date!(2026 - 01 - 02)),
                max: Some(date!(2026 - 01 - 01)),
            },
            above.clone(),
        ),
        (
            Rules::DateTime {
                min: Some(datetime!(2026-01-01 00:00:00.000_001_9 UTC)),
                max: Some(datetime!(2026-01-01 00:00:00.000_001 UTC)),
            },
            vec![],
        ),
        (
            Rules::DateTime {
                min: Some(datetime!(2026-01-01 00:00:00 -1)),
                max: Some(datetime!(2026-01-01 00:00:00 UTC)),
            },
            above.clone(),
        ),
        (
            Rules::DateTime {
                min: Some(datetime!(1969-12-31 23:59:59.999_999_5 UTC)),
                max: Some(datetime!(1969-12-31 23:59:59.999_999 UTC)),
            },
            vec![],
        ),
    ] {
        assert_eq!(problems_of("k", rules.clone()), found, "{rules:?}");
    }
}

#[test]
fn a_choice_offers_an_option_and_none_twice() {
    use ProblemName::*;
    use SettingName::*;
    assert!(problems_of("k", Rules::choice([Choice::new(A), Choice::archived(B)])).is_empty());
    assert_eq!(
        problems_of("k", Rules::choice([])),
        [(Options, NoOptions, None)]
    );
    assert_eq!(
        problems_of("k", Rules::choice([Choice::archived(A)])),
        [(Options, NoOptions, None)]
    );
    assert_eq!(
        problems_of("k", Rules::choice([Choice::new(A), Choice::archived(A)])),
        [(Options, RepeatedOption, None)]
    );
    assert_eq!(
        problems_of(
            "k",
            Rules::MultiChoice {
                options: vec![Choice::archived(A), Choice::archived(A)],
                min: Some(65),
                max: Some(65),
            }
        ),
        [
            (Options, NoOptions, None),
            (Options, RepeatedOption, None),
            (Min, TooLong, Some(64)),
            (Max, TooLong, Some(64))
        ]
    );
    assert_eq!(
        problems_of(
            "k",
            Rules::MultiChoice {
                options: vec![Choice::new(A)],
                min: Some(3),
                max: Some(2),
            }
        ),
        [(Min, MinAboveMax, None)]
    );
}

#[test]
fn a_reference_names_its_kind() {
    use ProblemName::*;
    use SettingName::*;
    assert!(problems_of("k", Rules::reference("file")).is_empty());
    assert!(problems_of("k", Rules::reference("a".repeat(40))).is_empty());
    for (kind, found) in [
        ("", vec![(Kind, NoKind, None)]),
        ("File", vec![(Kind, BadKind, None)]),
        ("2file", vec![(Kind, BadKind, None)]),
        (&"a".repeat(41), vec![(Kind, BadKind, None)]),
    ] {
        assert_eq!(problems_of("k", Rules::reference(kind)), found, "{kind:?}");
    }
    assert_eq!(
        problems_of(
            "",
            Rules::MultiReference {
                kind: String::new(),
                min: Some(5),
                max: Some(65),
            }
        ),
        [
            (Key, NoKey, None),
            (Kind, NoKind, None),
            (Max, TooLong, Some(64))
        ]
    );
    assert!(problems_of("k", Rules::multi_reference("file", 64)).is_empty());
}

#[test]
fn the_types_with_no_setting_have_no_problem() {
    for rules in [
        Rules::Boolean,
        Rules::Email,
        Rules::Phone,
        Rules::integer(),
        Rules::decimal(),
    ] {
        assert!(problems_of("k", rules).is_empty());
    }
}
