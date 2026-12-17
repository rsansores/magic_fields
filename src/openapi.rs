//! The schema of a value, for an application's OpenAPI document.

use utoipa::openapi::schema::{
    ArrayBuilder, Discriminator, ObjectBuilder, OneOfBuilder, Schema, SchemaFormat, Type,
};
use utoipa::openapi::{KnownFormat, Ref, RefOr};
use utoipa::{PartialSchema, ToSchema};

use crate::value::{MAX_CHOICES, MAX_EMAIL, MAX_INTEGER, MAX_PHONE, MAX_REFERENCES, MAX_TEXT};
use crate::{Reference, Value};

/// The pattern of a decimal as JSON writes it.
pub(crate) const DECIMAL_PATTERN: &str = r"^-?[0-9]+(\.[0-9]+)?$";

/// The pattern of a date as JSON writes it: `format: date` would refuse
/// the negative years the crate keeps.
pub(crate) const DATE_PATTERN: &str = r"^-?[0-9]{4}-[0-9]{2}-[0-9]{2}$";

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

/// One alternative of [`Value`]: the name of its component, its tag, what it
/// is, and its value's schema with what that value is.
struct Alternative {
    name: &'static str,
    tag: &'static str,
    description: &'static str,
    value: RefOr<Schema>,
}

impl Alternative {
    fn new(
        name: &'static str,
        tag: &'static str,
        description: &'static str,
        value: impl Into<RefOr<Schema>>,
    ) -> Self {
        Self {
            name,
            tag,
            description,
            value: value.into(),
        }
    }

    fn schema(self) -> (String, RefOr<Schema>) {
        let tag = ObjectBuilder::new()
            .schema_type(Type::String)
            .enum_values(Some([self.tag]))
            .description(Some(
                "The type of the field the value is for, which says what `value` holds.",
            ));
        let schema = ObjectBuilder::new()
            .description(Some(self.description))
            .property("type", tag)
            .required("type")
            .property("value", self.value)
            .required("value");
        (self.name.into(), RefOr::T(schema.into()))
    }
}

fn described(value: ObjectBuilder, description: &str) -> RefOr<Schema> {
    RefOr::T(value.description(Some(description)).into())
}

/// Every alternative of [`Value`], in the order of [`crate::FieldType`].
fn alternatives() -> [Alternative; 12] {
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
        .max_length(Some("-YYYY-MM-DD".len()))
        .pattern(Some(DATE_PATTERN));
    let moment = ObjectBuilder::new()
        .schema_type(Type::String)
        .format(Some(SchemaFormat::KnownFormat(KnownFormat::DateTime)));
    let choices = ArrayBuilder::new()
        .items(uuid())
        .min_items(Some(1))
        .max_items(Some(MAX_CHOICES))
        .unique_items(true)
        .description(Some(
            "The ids of the options chosen, each once, in the order the record holds them.",
        ));
    let references = ArrayBuilder::new()
        .items(Ref::from_schema_name(Reference::name()))
        .min_items(Some(1))
        .max_items(Some(MAX_REFERENCES))
        .unique_items(true)
        .description(Some(
            "The rows referenced, all of the field's kind, each once, in the order the record holds them.",
        ));
    [
        Alternative::new(
            "FieldValueText",
            "text",
            "The value of a text field.",
            described(string(MAX_TEXT), "The text, never empty."),
        ),
        Alternative::new(
            "FieldValueInteger",
            "integer",
            "The value of a whole-number field.",
            described(integer, "The whole number."),
        ),
        Alternative::new(
            "FieldValueDecimal",
            "decimal",
            "The value of a decimal field.",
            described(
                decimal,
                "The decimal number, written as a string so that no digit is lost: \
                 digits, optionally a point and more digits, a leading minus when negative.",
            ),
        ),
        Alternative::new(
            "FieldValueBoolean",
            "boolean",
            "The value of a yes-or-no field.",
            described(
                ObjectBuilder::new().schema_type(Type::Boolean),
                "Yes or no.",
            ),
        ),
        Alternative::new(
            "FieldValueDate",
            "date",
            "The value of a date field.",
            described(
                date,
                "The calendar date, as `YYYY-MM-DD`; a negative year carries a leading minus.",
            ),
        ),
        Alternative::new(
            "FieldValueDatetime",
            "datetime",
            "The value of a date-and-time field.",
            described(
                moment,
                "The moment, as RFC 3339 with its offset, to the microsecond.",
            ),
        ),
        Alternative::new(
            "FieldValueEmail",
            "email",
            "The value of an email field.",
            described(string(MAX_EMAIL), "The email address."),
        ),
        Alternative::new(
            "FieldValuePhone",
            "phone",
            "The value of a phone field.",
            described(string(MAX_PHONE), "The phone number."),
        ),
        Alternative::new(
            "FieldValueChoice",
            "choice",
            "The value of a field whose value is one of its options.",
            described(uuid(), "The id of the option chosen."),
        ),
        Alternative::new(
            "FieldValueMultiChoice",
            "multi_choice",
            "The value of a field whose value is one or more of its options.",
            choices.build(),
        ),
        Alternative::new(
            "FieldValueReference",
            "reference",
            "The value of a field whose value is a row of a kind the application declares.",
            Ref::from_schema_name(Reference::name()),
        ),
        Alternative::new(
            "FieldValueMultiReference",
            "multi_reference",
            "The value of a field whose value is one or more rows of a kind the application declares.",
            references.build(),
        ),
    ]
}

impl PartialSchema for Value {
    fn schema() -> RefOr<Schema> {
        let references: Vec<(&str, Ref)> = alternatives()
            .iter()
            .map(|a| (a.tag, Ref::from_schema_name(a.name)))
            .collect();
        let mapping: Vec<(&str, String)> = references
            .iter()
            .map(|(tag, reference)| (*tag, reference.ref_location.clone()))
            .collect();
        let one_of = references
            .into_iter()
            .fold(
                OneOfBuilder::new().description(Some(
                    "The value a record holds for a custom field, tagged with the field's type.",
                )),
                |one_of, (_, reference)| one_of.item(reference),
            )
            .discriminator(Some(Discriminator::with_mapping("type", mapping)));
        RefOr::T(one_of.into())
    }
}

impl ToSchema for Value {
    fn name() -> std::borrow::Cow<'static, str> {
        "FieldValue".into()
    }

    fn schemas(schemas: &mut Vec<(String, RefOr<Schema>)>) {
        schemas.extend(alternatives().into_iter().map(Alternative::schema));
        schemas.push((Reference::name().into(), Reference::schema()));
    }
}

#[cfg(test)]
mod tests;
