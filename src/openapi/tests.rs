use std::collections::BTreeSet;

use utoipa::openapi::{ComponentsBuilder, RefOr, Schema};
use utoipa::{PartialSchema, ToSchema};

use super::{DATE_PATTERN, DECIMAL_PATTERN};
use crate::{
    Choice, DefinitionProblem, Field, FieldType, ProblemName, Reference, Refused, Rule, Rules,
    SettingName, Value,
};

fn schemas() -> serde_json::Value {
    let mut all: Vec<(String, RefOr<Schema>)> = Vec::new();
    for (name, schema, more) in [
        (
            Value::name(),
            Value::schema(),
            Value::schemas as fn(&mut Vec<_>),
        ),
        (Reference::name(), Reference::schema(), Reference::schemas),
        (FieldType::name(), FieldType::schema(), FieldType::schemas),
        (Refused::name(), Refused::schema(), Refused::schemas),
        (Rule::name(), Rule::schema(), Rule::schemas),
        (Field::name(), Field::schema(), Field::schemas),
        (Rules::name(), Rules::schema(), Rules::schemas),
        (Choice::name(), Choice::schema(), Choice::schemas),
        (
            DefinitionProblem::name(),
            DefinitionProblem::schema(),
            DefinitionProblem::schemas,
        ),
        (
            SettingName::name(),
            SettingName::schema(),
            SettingName::schemas,
        ),
        (
            ProblemName::name(),
            ProblemName::schema(),
            ProblemName::schemas,
        ),
    ] {
        all.push((name.into_owned(), schema));
        more(&mut all);
    }
    let components = ComponentsBuilder::new().schemas_from_iter(all).build();
    serde_json::to_value(components).unwrap()
}

/// `src/snapshots/schemas.json`: the schemas an application's OpenAPI
/// document carries. `UPDATE_SNAPSHOTS=1` writes it anew; read the
/// difference before committing it.
#[test]
fn the_schemas_are_the_snapshot() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/snapshots/schemas.json");
    let text = serde_json::to_string_pretty(&schemas()).unwrap() + "\n";
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(path, &text).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        text,
        "UPDATE_SNAPSHOTS=1 writes it anew"
    );
}

/// The alternatives of `FieldValue`, each with its tag, through the mapping
/// of its discriminator.
fn alternatives(schemas: &serde_json::Value) -> Vec<(String, serde_json::Value)> {
    let union = &schemas["schemas"]["FieldValue"];
    assert_eq!(union["discriminator"]["propertyName"], "type");
    union["discriminator"]["mapping"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(tag, reference)| {
            let name = reference
                .as_str()
                .unwrap()
                .strip_prefix("#/components/schemas/")
                .unwrap();
            (tag.clone(), schemas["schemas"][name].clone())
        })
        .collect()
}

#[test]
fn every_alternative_of_a_value_is_a_described_component_its_tag_maps_to() {
    let schemas = schemas();
    let union = &schemas["schemas"]["FieldValue"];
    let items = union["oneOf"].as_array().unwrap();
    let one_of: BTreeSet<&str> = items
        .iter()
        .map(|alternative| alternative["$ref"].as_str().unwrap())
        .collect();
    let mapped: BTreeSet<&str> = union["discriminator"]["mapping"]
        .as_object()
        .unwrap()
        .values()
        .map(|reference| reference.as_str().unwrap())
        .collect();
    assert_eq!(items.len(), 12, "an alternative per type");
    assert_eq!(one_of.len(), 12, "no alternative twice");
    assert_eq!(one_of, mapped, "the mapping names every alternative");

    for (tag, alternative) in alternatives(&schemas) {
        assert_eq!(alternative["properties"]["type"]["enum"][0], tag.as_str());
        assert!(alternative["description"].is_string(), "{tag}");
        assert!(alternative["properties"]["type"]["description"].is_string());
        let value = &alternative["properties"]["value"];
        let described = value["description"].is_string()
            || value["$ref"]
                .as_str()
                .and_then(|r| r.strip_prefix("#/components/schemas/"))
                .is_some_and(|name| schemas["schemas"][name]["description"].is_string());
        assert!(described, "{tag}: {value}");
        let read = serde_json::from_value::<FieldType>(serde_json::json!(tag));
        assert!(read.is_ok(), "{tag} is a type");
    }
    for property in ["kind", "id"] {
        let described = &schemas["schemas"]["FieldReference"]["properties"][property];
        assert!(described["description"].is_string(), "{property}");
    }
}

#[test]
fn every_text_and_number_of_a_value_is_bounded() {
    let schemas = schemas();
    for (tag, alternative) in alternatives(&schemas) {
        let value = &alternative["properties"]["value"];
        match value["type"].as_str() {
            Some("string") if value["format"].is_null() => {
                assert!(value["maxLength"].is_u64(), "{tag}: {value}");
            }
            Some("integer") => {
                assert!(value["maximum"].is_number() && value["minimum"].is_number())
            }
            Some("array") => assert!(value["maxItems"].is_u64(), "{tag}"),
            _ => {}
        }
    }
    let kind = &schemas["schemas"]["FieldReference"]["properties"]["kind"];
    assert_eq!(kind["maxLength"], 40);
}

#[test]
fn the_decimal_pattern_takes_what_the_crate_reads() {
    let pattern = regex::Regex::new(DECIMAL_PATTERN).unwrap();
    for text in [
        "0", "-1", "12.50", "-0.001", "1.", ".5", "+1", "1e3", " 1", "-", "",
    ] {
        let read =
            serde_json::from_value::<Value>(serde_json::json!({"type": "decimal", "value": text}));
        assert_eq!(pattern.is_match(text), read.is_ok(), "{text:?}");
    }
}

#[test]
fn the_date_pattern_takes_what_the_crate_writes() {
    let pattern = regex::Regex::new(DATE_PATTERN).unwrap();
    for date in [
        crate::MIN_DATE,
        time::macros::date!(-0001 - 01 - 01),
        time::macros::date!(0000 - 01 - 01),
        time::macros::date!(2026 - 12 - 16),
        crate::MAX_DATE,
    ] {
        let written = serde_json::to_value(Value::Date(date)).unwrap();
        let text = written["value"].as_str().unwrap();
        assert!(pattern.is_match(text), "{text:?}");
    }
}

/// The alternatives of `FieldRules`, each with its tag.
fn rules_alternatives(schemas: &serde_json::Value) -> Vec<(String, serde_json::Value)> {
    let union = &schemas["schemas"]["FieldRules"];
    assert_eq!(union["discriminator"]["propertyName"], "type");
    union["discriminator"]["mapping"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(tag, reference)| {
            let name = reference
                .as_str()
                .unwrap()
                .strip_prefix("#/components/schemas/")
                .unwrap();
            (tag.clone(), schemas["schemas"][name].clone())
        })
        .collect()
}

/// Each type's rules with every setting set, as the crate writes them.
fn every_setting() -> Vec<Rules> {
    use time::macros::{date, datetime};
    let options = vec![Choice::new(uuid::Uuid::nil())];
    vec![
        Rules::Text {
            min_length: Some(1),
            max_length: Some(10),
            pattern: Some(crate::Pattern::new("^a").unwrap()),
        },
        Rules::Integer {
            min: Some(1),
            max: Some(2),
        },
        Rules::Decimal {
            min: Some(1.into()),
            max: Some(2.into()),
            scale: Some(2),
        },
        Rules::Boolean,
        Rules::Date {
            min: Some(date!(2026 - 01 - 01)),
            max: Some(date!(2026 - 12 - 31)),
        },
        Rules::DateTime {
            min: Some(datetime!(2026-01-01 00:00 UTC)),
            max: Some(datetime!(2026-12-31 00:00 UTC)),
        },
        Rules::Email,
        Rules::Phone,
        Rules::Choice {
            options: options.clone(),
        },
        Rules::MultiChoice {
            options,
            min: Some(1),
            max: Some(2),
        },
        Rules::reference("file"),
        Rules::MultiReference {
            kind: "file".into(),
            min: Some(1),
            max: Some(2),
        },
    ]
}

#[test]
fn every_alternative_of_the_rules_is_a_described_component_its_tag_maps_to() {
    let schemas = schemas();
    let union = &schemas["schemas"]["FieldRules"];
    assert!(union["description"].is_string());
    let one_of: BTreeSet<&str> = union["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .map(|alternative| alternative["$ref"].as_str().unwrap())
        .collect();
    let mapped: BTreeSet<&str> = union["discriminator"]["mapping"]
        .as_object()
        .unwrap()
        .values()
        .map(|reference| reference.as_str().unwrap())
        .collect();
    assert_eq!(one_of.len(), 12, "an alternative per type");
    assert_eq!(one_of, mapped, "the mapping names every alternative");
    for (tag, alternative) in rules_alternatives(&schemas) {
        assert!(alternative["description"].is_string(), "{tag}");
        assert_eq!(alternative["properties"]["type"]["enum"][0], tag.as_str());
        for (name, property) in alternative["properties"].as_object().unwrap() {
            let described = property["description"].is_string()
                || property["$ref"].is_string()
                || property["items"]["$ref"].is_string() && property["description"].is_string();
            assert!(described, "{tag}.{name}: {property}");
        }
    }
    for property in ["id", "archived"] {
        let described = &schemas["schemas"]["FieldChoice"]["properties"][property];
        assert!(described["description"].is_string(), "{property}");
    }
    assert!(schemas["schemas"]["FieldChoice"]["description"].is_string());
}

/// Every setting the crate writes is a property of its type's alternative,
/// and the ones it always writes are the required ones: the schema is the
/// JSON, key for key.
#[test]
fn each_alternative_has_the_settings_the_crate_writes() {
    let schemas = schemas();
    let alternatives: std::collections::BTreeMap<String, serde_json::Value> =
        rules_alternatives(&schemas).into_iter().collect();
    let every = every_setting();
    assert_eq!(every.len(), alternatives.len());
    for rules in every {
        let tag = rules.field_type().as_str();
        let alternative = &alternatives[tag];
        let written = serde_json::to_value(&rules).unwrap();
        let written: BTreeSet<&str> = written
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let properties: BTreeSet<&str> = alternative["properties"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(written, properties, "{tag}");

        let bare = match rules {
            Rules::Choice { .. } => Rules::choice([]),
            Rules::MultiChoice { .. } => Rules::multi_choice([]),
            Rules::Reference { .. } => Rules::reference("file"),
            Rules::MultiReference { kind, .. } => Rules::MultiReference {
                kind,
                min: None,
                max: None,
            },
            Rules::Text { .. } => Rules::Text {
                min_length: None,
                max_length: None,
                pattern: None,
            },
            Rules::Integer { .. } => Rules::integer(),
            Rules::Decimal { .. } => Rules::decimal(),
            Rules::Date { .. } => Rules::Date {
                min: None,
                max: None,
            },
            Rules::DateTime { .. } => Rules::DateTime {
                min: None,
                max: None,
            },
            other => other,
        };
        let always = serde_json::to_value(&bare).unwrap();
        let always: BTreeSet<&str> = always
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let required: BTreeSet<&str> = alternative["required"]
            .as_array()
            .unwrap()
            .iter()
            .map(|name| name.as_str().unwrap())
            .collect();
        assert_eq!(always, required, "{tag}");
    }
}

#[test]
fn a_field_is_its_rules_beside_its_id_key_and_whether_it_is_required() {
    let schemas = schemas();
    let field = &schemas["schemas"]["Field"];
    assert!(field["description"].is_string());
    let parts = field["allOf"].as_array().unwrap();
    assert_eq!(parts[0]["$ref"], "#/components/schemas/FieldRules");
    let own = &parts[1];
    let written = serde_json::to_value(Field::new(uuid::Uuid::nil(), "k", Rules::Boolean)).unwrap();
    let properties: BTreeSet<&str> = own["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let keys: BTreeSet<&str> = written
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .filter(|k| *k != "type")
        .collect();
    assert_eq!(properties, keys);
    for property in properties {
        assert!(
            own["properties"][property]["description"].is_string(),
            "{property}"
        );
    }
    assert_eq!(
        own["required"],
        serde_json::json!(["id", "key"]),
        "`required` is false when left out"
    );
    let read: Field = serde_json::from_value(serde_json::json!({
        "id": uuid::Uuid::nil(), "key": "k", "type": "boolean"
    }))
    .unwrap();
    assert!(!read.is_required());
    for (name, schema) in ["Field", "FieldRules", "FieldChoice", "FieldRulesText"]
        .map(|n| (n, &schemas["schemas"][n]))
    {
        assert!(schema.is_object(), "{name} registered");
    }
}

#[test]
fn every_bound_of_the_rules_is_bounded() {
    let schemas = schemas();
    for (tag, alternative) in rules_alternatives(&schemas) {
        for (name, property) in alternative["properties"].as_object().unwrap() {
            match property["type"].as_str() {
                Some("string") if property["format"].is_null() && property["enum"].is_null() => {
                    assert!(property["maxLength"].is_u64(), "{tag}.{name}: {property}");
                }
                Some("integer") => assert!(
                    property["maximum"].is_number() && property["minimum"].is_number(),
                    "{tag}.{name}"
                ),
                Some("array") => {
                    assert!(property["maxItems"].is_u64(), "{tag}.{name}: {property}");
                }
                _ => {}
            }
        }
    }
}

/// A key is bounded by `MAX_KEY` wherever it is published: in a field and
/// in a refusal.
#[test]
fn a_key_is_bounded_by_max_key_everywhere() {
    let schemas = schemas();
    let own = &schemas["schemas"]["Field"]["allOf"][1]["properties"]["key"];
    let refused = &schemas["schemas"]["FieldRefusal"]["allOf"][1]["properties"]["field"];
    for key in [own, refused] {
        assert_eq!(key["maxLength"], crate::MAX_KEY, "{key}");
    }
}

/// A definition's problem says one of the crate's limits as its `max`:
/// published bounded by the largest.
#[test]
fn a_problem_s_max_is_bounded_by_the_largest_limit() {
    use crate::{MAX_CHOICES, MAX_KEY, MAX_KIND, MAX_OPTIONS, MAX_REFERENCES, MAX_TEXT};
    let largest = [
        MAX_TEXT,
        MAX_KEY,
        MAX_OPTIONS,
        MAX_CHOICES,
        MAX_REFERENCES,
        MAX_KIND,
    ]
    .into_iter()
    .max()
    .unwrap();
    let max = &schemas()["schemas"]["FieldDefinitionProblem"]["properties"]["max"];
    assert_eq!(max["maximum"], largest, "{max}");
}
