use std::collections::BTreeSet;

use utoipa::openapi::{ComponentsBuilder, RefOr, Schema};
use utoipa::{PartialSchema, ToSchema};

use super::{DATE_PATTERN, DECIMAL_PATTERN};
use crate::{FieldType, Reference, Refused, Rule, Value};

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
