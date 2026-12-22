//! The schema of a value, for an application's OpenAPI document.

use utoipa::openapi::schema::{
    ArrayBuilder, Discriminator, ObjectBuilder, OneOfBuilder, Schema, SchemaFormat, Type,
};
use utoipa::openapi::{KnownFormat, Ref, RefOr};
use utoipa::{PartialSchema, ToSchema};

use crate::field::MAX_PATTERN;
use crate::value::{
    MAX_CHOICES, MAX_EMAIL, MAX_INTEGER, MAX_KIND, MAX_PHONE, MAX_REFERENCES, MAX_TEXT,
};
use crate::{Choice, Field, Reference, Rules, Value};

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

/// A count a definition sets: a whole number from 0.
fn count(description: &str) -> RefOr<Schema> {
    // An unsigned 32-bit count: `int32` would say a half of it.
    let count = ObjectBuilder::new()
        .schema_type(Type::Integer)
        .minimum(Some(0))
        .maximum(Some(u32::MAX));
    described(count, description)
}

/// A bound of a whole-number field.
fn integer_bound(description: &str) -> RefOr<Schema> {
    let bound = ObjectBuilder::new()
        .schema_type(Type::Integer)
        .format(Some(SchemaFormat::KnownFormat(KnownFormat::Int64)))
        .minimum(Some(-MAX_INTEGER as f64))
        .maximum(Some(MAX_INTEGER as f64));
    described(bound, description)
}

/// A bound of a decimal field, written as its value is.
fn decimal_bound(description: &str) -> RefOr<Schema> {
    let bound = ObjectBuilder::new()
        .schema_type(Type::String)
        .max_length(Some(30))
        .pattern(Some(DECIMAL_PATTERN));
    described(bound, description)
}

/// A bound of a date field, written as its value is.
fn date_bound(description: &str) -> RefOr<Schema> {
    let bound = ObjectBuilder::new()
        .schema_type(Type::String)
        .max_length(Some("-YYYY-MM-DD".len()))
        .pattern(Some(DATE_PATTERN));
    described(bound, description)
}

/// A bound of a date-and-time field, written as its value is.
fn moment_bound(description: &str) -> RefOr<Schema> {
    let bound = ObjectBuilder::new()
        .schema_type(Type::String)
        .format(Some(SchemaFormat::KnownFormat(KnownFormat::DateTime)));
    described(bound, description)
}

/// The kind of a reference field.
fn kind() -> RefOr<Schema> {
    let kind = ObjectBuilder::new()
        .schema_type(Type::String)
        .min_length(Some(1))
        .max_length(Some(MAX_KIND))
        .pattern(Some("^[a-z][a-z0-9_]*$"));
    described(
        kind,
        "The kind of row it references, as the application declares it: `file`, `user`, a record of its own.",
    )
}

/// The options of a choice field.
fn options() -> RefOr<Schema> {
    ArrayBuilder::new()
        .items(Ref::from_schema_name(Choice::name()))
        .description(Some(
            "The options of the field, archived ones included, in the order the application offers them.",
        ))
        .build()
        .into()
}

/// One alternative of [`Rules`]: the name of its component, its tag, what it
/// is, and its settings, each with whether it is always there.
struct Setting(&'static str, RefOr<Schema>, bool);

struct RulesAlternative {
    name: &'static str,
    tag: &'static str,
    description: &'static str,
    settings: Vec<Setting>,
}

impl RulesAlternative {
    fn schema(self) -> (String, RefOr<Schema>) {
        let tag = ObjectBuilder::new()
            .schema_type(Type::String)
            .enum_values(Some([self.tag]))
            .description(Some(
                "The type of the field, which says which rules follow and what its values are.",
            ));
        let schema = self.settings.into_iter().fold(
            ObjectBuilder::new()
                .description(Some(self.description))
                .property("type", tag)
                .required("type"),
            |schema, Setting(name, setting, required)| {
                let schema = schema.property(name, setting);
                if required {
                    schema.required(name)
                } else {
                    schema
                }
            },
        );
        (self.name.into(), RefOr::T(schema.into()))
    }
}

/// Every alternative of [`Rules`], in the order of [`crate::FieldType`].
fn rules_alternatives() -> [RulesAlternative; 12] {
    let alternative = |name, tag, description, settings| RulesAlternative {
        name,
        tag,
        description,
        settings,
    };
    let least_most = |least: fn(&str) -> RefOr<Schema>, what: &str| {
        vec![
            Setting(
                "min",
                least(&format!("The least {what} may be; none when left out.")),
                false,
            ),
            Setting(
                "max",
                least(&format!("The most {what} may be; none when left out.")),
                false,
            ),
        ]
    };
    let counted = |what: &str, limit: usize| {
        vec![
            Setting(
                "min",
                count(&format!("The fewest {what} it may hold; one when left out.")),
                false,
            ),
            Setting(
                "max",
                count(&format!(
                    "The most {what} it may hold, never more than {limit} whatever it says; {limit} when left out."
                )),
                false,
            ),
        ]
    };
    let pattern = ObjectBuilder::new()
        .schema_type(Type::String)
        .max_length(Some(MAX_PATTERN));
    let mut decimal = least_most(decimal_bound, "the number");
    decimal.push(Setting(
        "scale",
        count("The most digits it may have after the point, trailing zeros not counted; any when left out."),
        false,
    ));
    let mut multi_choice = vec![Setting("options", options(), true)];
    multi_choice.extend(counted("options", MAX_CHOICES));
    let mut multi_reference = vec![Setting("kind", kind(), true)];
    multi_reference.extend(counted("rows", MAX_REFERENCES));
    [
        alternative(
            "FieldRulesText",
            "text",
            "The rules of a text field.",
            vec![
                Setting(
                    "min_length",
                    count("The fewest characters it may have; one when left out."),
                    false,
                ),
                Setting(
                    "max_length",
                    count(&format!(
                        "The most characters it may have, never more than {MAX_TEXT} whatever it says; {MAX_TEXT} when left out."
                    )),
                    false,
                ),
                Setting(
                    "pattern",
                    described(
                        pattern,
                        "What it must match, as a regular expression of the Rust `regex` crate: \
                         anywhere in the text unless it is anchored (`^…$`); none when left out.",
                    ),
                    false,
                ),
            ],
        ),
        alternative(
            "FieldRulesInteger",
            "integer",
            "The rules of a whole-number field.",
            least_most(integer_bound, "the number"),
        ),
        alternative(
            "FieldRulesDecimal",
            "decimal",
            "The rules of a decimal field.",
            decimal,
        ),
        alternative(
            "FieldRulesBoolean",
            "boolean",
            "The rules of a yes-or-no field: none but its type.",
            vec![],
        ),
        alternative(
            "FieldRulesDate",
            "date",
            "The rules of a date field.",
            least_most(date_bound, "the date"),
        ),
        alternative(
            "FieldRulesDatetime",
            "datetime",
            "The rules of a date-and-time field.",
            least_most(moment_bound, "the moment"),
        ),
        alternative(
            "FieldRulesEmail",
            "email",
            "The rules of an email field: an address with something, an `@` and a host with a dot, and no space.",
            vec![],
        ),
        alternative(
            "FieldRulesPhone",
            "phone",
            "The rules of a phone field: 7 to 15 digits, and nothing else but spaces and `+-().`.",
            vec![],
        ),
        alternative(
            "FieldRulesChoice",
            "choice",
            "The rules of a field whose value is one of its options.",
            vec![Setting("options", options(), true)],
        ),
        alternative(
            "FieldRulesMultiChoice",
            "multi_choice",
            "The rules of a field whose value is one or more of its options, each once.",
            multi_choice,
        ),
        alternative(
            "FieldRulesReference",
            "reference",
            "The rules of a field whose value is a row of a kind the application declares.",
            vec![Setting("kind", kind(), true)],
        ),
        alternative(
            "FieldRulesMultiReference",
            "multi_reference",
            "The rules of a field whose value is one or more rows of a kind the application declares, each once.",
            multi_reference,
        ),
    ]
}

impl PartialSchema for Rules {
    fn schema() -> RefOr<Schema> {
        let alternatives = rules_alternatives();
        let mapping: Vec<(&str, String)> = alternatives
            .iter()
            .map(|a| (a.tag, Ref::from_schema_name(a.name).ref_location))
            .collect();
        let one_of = alternatives
            .iter()
            .fold(
                OneOfBuilder::new().description(Some(
                    "The rules of a custom field's type: what a value of it may be, tagged with the type.",
                )),
                |one_of, a| one_of.item(Ref::from_schema_name(a.name)),
            )
            .discriminator(Some(Discriminator::with_mapping("type", mapping)));
        RefOr::T(one_of.into())
    }
}

impl ToSchema for Rules {
    fn name() -> std::borrow::Cow<'static, str> {
        "FieldRules".into()
    }

    fn schemas(schemas: &mut Vec<(String, RefOr<Schema>)>) {
        schemas.extend(
            rules_alternatives()
                .into_iter()
                .map(RulesAlternative::schema),
        );
        schemas.push((Choice::name().into(), Choice::schema()));
    }
}

impl PartialSchema for Field {
    fn schema() -> RefOr<Schema> {
        let id = uuid().description(Some(
            "Its id: the key of its row in the application's definitions.",
        ));
        let key = ObjectBuilder::new()
            .schema_type(Type::String)
            .max_length(Some(255))
            .description(Some("The name a refusal and an integration know it by."));
        let required = ObjectBuilder::new()
            .schema_type(Type::Boolean)
            .default(Some(false.into()))
            .description(Some("Whether a record may not be without a value for it."));
        let own = ObjectBuilder::new()
            .property("id", id)
            .required("id")
            .property("key", key)
            .required("key")
            .property("required", required);
        let field = utoipa::openapi::schema::AllOfBuilder::new()
            .description(Some(
                "A custom field as the crate checks a value against it: its id, its key, \
                 whether it is required, and the rules of its type, tagged with the type.",
            ))
            .item(Ref::from_schema_name(Rules::name()))
            .item(own);
        RefOr::T(field.into())
    }
}

impl ToSchema for Field {
    fn name() -> std::borrow::Cow<'static, str> {
        "Field".into()
    }

    fn schemas(schemas: &mut Vec<(String, RefOr<Schema>)>) {
        schemas.push((Rules::name().into(), Rules::schema()));
        Rules::schemas(schemas);
    }
}

#[cfg(test)]
mod tests;
