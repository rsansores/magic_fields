//! The schema of a value, for an application's OpenAPI document.

use utoipa::openapi::schema::{
    ArrayBuilder, Discriminator, ObjectBuilder, OneOfBuilder, Schema, SchemaFormat, Type,
};
use utoipa::openapi::{KnownFormat, RefOr};
use utoipa::{PartialSchema, ToSchema};

use crate::value::{MAX_CHOICES, MAX_EMAIL, MAX_INTEGER, MAX_PHONE, MAX_TEXT};
use crate::{Reference, Value};

/// The pattern of a decimal as JSON writes it.
pub(crate) const DECIMAL_PATTERN: &str = r"^-?[0-9]+(\.[0-9]+)?$";

fn string(max: usize) -> ObjectBuilder {
    ObjectBuilder::new()
        .schema_type(Type::String)
        .min_length(Some(1))
        .max_length(Some(max))
}

fn uuid() -> ObjectBuilder {
    ObjectBuilder::new()
        .schema_type(Type::String)
        .format(Some(SchemaFormat::KnownFormat(KnownFormat::Uuid)))
}

fn variant(tag: &str, description: &str, value: impl Into<RefOr<Schema>>) -> Schema {
    ObjectBuilder::new()
        .description(Some(description))
        .property(
            "type",
            ObjectBuilder::new()
                .schema_type(Type::String)
                .enum_values(Some([tag])),
        )
        .required("type")
        .property("value", value)
        .required("value")
        .into()
}

impl PartialSchema for Value {
    fn schema() -> RefOr<Schema> {
        let integer = ObjectBuilder::new()
            .schema_type(Type::Integer)
            .format(Some(SchemaFormat::KnownFormat(KnownFormat::Int64)))
            .minimum(Some(-MAX_INTEGER as f64))
            .maximum(Some(MAX_INTEGER as f64));
        let decimal = ObjectBuilder::new()
            .schema_type(Type::String)
            .max_length(Some(30))
            .pattern(Some(DECIMAL_PATTERN));
        let date = ObjectBuilder::new()
            .schema_type(Type::String)
            .format(Some(SchemaFormat::KnownFormat(KnownFormat::Date)));
        let moment = ObjectBuilder::new()
            .schema_type(Type::String)
            .format(Some(SchemaFormat::KnownFormat(KnownFormat::DateTime)));
        let choices = ArrayBuilder::new()
            .items(uuid())
            .min_items(Some(1))
            .max_items(Some(MAX_CHOICES))
            .unique_items(true);
        let one_of = OneOfBuilder::new()
            .description(Some(
                "The value a record holds for a custom field, tagged with the field's type.",
            ))
            .item(variant("text", "A text.", string(MAX_TEXT)))
            .item(variant("integer", "A whole number.", integer))
            .item(variant(
                "decimal",
                "A decimal number, written as a string so that no digit is lost.",
                decimal,
            ))
            .item(variant(
                "boolean",
                "Yes or no.",
                ObjectBuilder::new().schema_type(Type::Boolean),
            ))
            .item(variant("date", "A calendar date.", date))
            .item(variant("datetime", "A moment, to the microsecond.", moment))
            .item(variant("email", "An email address.", string(MAX_EMAIL)))
            .item(variant("phone", "A phone number.", string(MAX_PHONE)))
            .item(variant("choice", "The id of the option chosen.", uuid()))
            .item(variant(
                "multi_choice",
                "The ids of the options chosen, in their order.",
                choices,
            ))
            .item(variant(
                "reference",
                "A row of a kind the application declares.",
                Reference::schema(),
            ))
            .discriminator(Some(Discriminator::new("type")));
        RefOr::T(one_of.into())
    }
}

impl ToSchema for Value {
    fn name() -> std::borrow::Cow<'static, str> {
        "FieldValue".into()
    }

    fn schemas(schemas: &mut Vec<(String, RefOr<Schema>)>) {
        schemas.push((Reference::name().into(), Reference::schema()));
    }
}

#[cfg(test)]
mod tests;
