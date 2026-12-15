use utoipa::openapi::{ComponentsBuilder, RefOr, Schema};
use utoipa::{PartialSchema, ToSchema};

use super::DECIMAL_PATTERN;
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

#[test]
fn every_text_and_number_of_a_value_is_bounded() {
    let schemas = schemas();
    let variants = schemas["schemas"]["FieldValue"]["oneOf"]
        .as_array()
        .unwrap();
    assert_eq!(variants.len(), 11, "a variant per type");
    for variant in variants {
        let tag = &variant["properties"]["type"]["enum"][0];
        let value = &variant["properties"]["value"];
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
