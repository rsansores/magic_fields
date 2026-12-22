//! Why a value is refused, and why a read or a write failed.

use serde::Serialize;
use uuid::Uuid;

use crate::{FieldType, Value};

/// A value refused for a field: the field's key, and the rule it breaks.
///
/// What an API answers a caller, as JSON `{"field": …, "rule": …, …}`: the
/// rule's name and what it needs to be said (`{"field": "plate", "rule":
/// "too_long", "max": 10}`). The words are the application's.
///
/// ```
/// use magic_fields::{Field, Rule, Rules, Value};
/// use uuid::Uuid;
///
/// let plate = Field::new(Uuid::nil(), "plate", Rules::text(3));
/// let refused = plate.validate(Some(&Value::Text("ABCD".into())), None).unwrap_err();
/// assert_eq!(refused.rule(), &Rule::TooLong { max: 3 });
/// assert_eq!(
///     serde_json::to_string(&refused).unwrap(),
///     r#"{"field":"plate","rule":"too_long","max":3}"#,
/// );
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, thiserror::Error)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(as = FieldRefusal, description = "A value refused for a custom field: the key of the field, and the rule the value breaks."))]
#[error("`{field}`: {rule}")]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "FieldRefusal"))]
pub struct Refused {
    /// The key of the field.
    #[cfg_attr(feature = "utoipa", schema(max_length = 255))]
    // `MAX_KEY`: a test holds them equal
    field: String,
    /// The rule broken.
    #[serde(flatten)]
    #[cfg_attr(test, ts(flatten))]
    rule: Rule,
}

impl Refused {
    /// The field `field` refuses its value for `rule`.
    pub fn new(field: impl Into<String>, rule: Rule) -> Self {
        Self {
            field: field.into(),
            rule,
        }
    }

    /// The key of the field.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The rule its value breaks.
    pub fn rule(&self) -> &Rule {
        &self.rule
    }
}

/// A rule a value breaks.
///
/// JSON writes it as its name in `rule`, beside what it needs to be said.
///
/// ```
/// use magic_fields::{Rule, Value};
///
/// let rule = Rule::TooLarge { max: Value::Integer(10) };
/// assert_eq!(
///     serde_json::to_string(&rule).unwrap(),
///     r#"{"rule":"too_large","max":{"type":"integer","value":10}}"#,
/// );
/// assert_eq!(rule.to_string(), "larger than the most allowed");
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, thiserror::Error)]
#[serde(tag = "rule", rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "FieldRule"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(as = FieldRule, description = "A rule a value of a custom field breaks, and what it needs to be said."))]
#[non_exhaustive]
pub enum Rule {
    /// The field is required, and has no value.
    #[error("a value is required")]
    Required,
    /// The value is of another type than the field.
    #[error("a value of type {expected} is expected, not {got}")]
    WrongType {
        /// The field's type.
        expected: FieldType,
        /// The value's.
        got: FieldType,
    },
    /// The value is an empty text, no option or no reference at all: no
    /// value is written as none.
    #[error("an empty value is no value")]
    Empty,
    /// The text has fewer characters than `min`.
    #[error("at least {min} characters")]
    TooShort {
        /// The fewest it may have.
        min: u32,
    },
    /// The text has more characters than `max`.
    #[error("at most {max} characters")]
    TooLong {
        /// The most it may have.
        max: u32,
    },
    /// The text holds the character U+0000, which PostgreSQL keeps in no
    /// text.
    #[error("holds the character U+0000")]
    NulCharacter,
    /// The text does not match the field's pattern.
    #[error("does not match the field's pattern")]
    Pattern,
    /// The number, date or moment is before `min`: the field's least, or
    /// what the crate holds at all ([`MIN_DATE`](crate::MIN_DATE),
    /// [`MIN_DATETIME`](crate::MIN_DATETIME), `-`[`MAX_INTEGER`](crate::MAX_INTEGER)).
    #[error("smaller than the least allowed")]
    TooSmall {
        /// The least it may be.
        min: Value,
    },
    /// The number, date or moment is after `max`: the field's most, or what
    /// the crate holds at all ([`MAX_DATE`](crate::MAX_DATE),
    /// [`MAX_DATETIME`](crate::MAX_DATETIME), [`MAX_INTEGER`](crate::MAX_INTEGER)).
    #[error("larger than the most allowed")]
    TooLarge {
        /// The most it may be.
        max: Value,
    },
    /// The decimal has more than `scale` digits after the point.
    #[error("at most {scale} digits after the point")]
    TooManyDecimals {
        /// The most it may have.
        scale: u32,
    },
    /// The moment is finer than a microsecond, which the database keeps.
    #[error("finer than a microsecond")]
    TooPrecise,
    /// The text is no email address.
    #[error("not an email address")]
    NotEmail,
    /// The text is no phone number.
    #[error("not a phone number")]
    NotPhone,
    /// The option is none of the field's.
    #[error("{id} is no option of the field")]
    UnknownChoice {
        /// The option.
        #[cfg_attr(test, ts(type = "string"))]
        id: Uuid,
    },
    /// The option is archived, and the record did not hold it.
    #[error("{id} is archived")]
    ArchivedChoice {
        /// The option.
        #[cfg_attr(test, ts(type = "string"))]
        id: Uuid,
    },
    /// The option is chosen twice.
    #[error("{id} is chosen twice")]
    RepeatedChoice {
        /// The option.
        #[cfg_attr(test, ts(type = "string"))]
        id: Uuid,
    },
    /// Fewer options are chosen than `min`.
    #[error("at least {min} options")]
    TooFewChoices {
        /// The fewest it may hold.
        min: u32,
    },
    /// More options are chosen than `max`.
    #[error("at most {max} options")]
    TooManyChoices {
        /// The most it may hold.
        max: u32,
    },
    /// The row is referenced twice.
    #[error("{id} is referenced twice")]
    RepeatedReference {
        /// The key of the row.
        #[cfg_attr(test, ts(type = "string"))]
        id: Uuid,
    },
    /// Fewer rows are referenced than `min`.
    #[error("at least {min} references")]
    TooFewReferences {
        /// The fewest it may hold.
        min: u32,
    },
    /// More rows are referenced than `max`.
    #[error("at most {max} references")]
    TooManyReferences {
        /// The most it may hold.
        max: u32,
    },
    /// The reference is of another kind than the field's.
    #[error("a reference of kind {expected} is expected")]
    ReferenceKind {
        /// The field's kind.
        #[cfg_attr(feature = "utoipa", schema(max_length = 40))]
        expected: String,
    },
    /// The row referenced is not there (the foreign key said so when the
    /// value was written).
    #[error("the row referenced is not there")]
    ReferenceNotFound,
}

/// Why a read or a write of values failed.
///
/// [`Refused`](Self::Refused) is the caller's to correct, each value
/// naming its field; [`Database`](Self::Database) is the application's.
///
/// ```
/// use magic_fields::{Error, Refused, Rule};
///
/// fn status(e: &Error) -> u16 {
///     match e {
///         Error::Refused(_) | Error::UnknownField(_) | Error::Repeated(_) => 422,
///         Error::OwnerNotFound(_) => 404,
///         _ => 500,
///     }
/// }
/// let e = Error::Refused(vec![Refused::new("plate", Rule::Required)]);
/// assert_eq!(status(&e), 422);
/// assert_eq!(e.to_string(), "1 refused");
/// ```
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The database refused a statement, or could not be reached.
    #[error("database: {0}")]
    Database(#[from] sqlx::Error),
    /// Values refused, each naming its field; nothing was written.
    #[error("{} refused", .0.len())]
    Refused(Vec<Refused>),
    /// The record whose values were to be written is not there, or the
    /// connection cannot see it.
    #[error("no record {0}")]
    OwnerNotFound(Uuid),
    /// A value was written for a field the application's definitions do
    /// not have.
    #[error("no field {0}")]
    UnknownField(Uuid),
    /// A reference field's kind is none the table of values was declared
    /// with ([`Values::reference`](crate::Values::reference)).
    #[error("`{field}` references a {kind}, which the table of values has no column for")]
    UnknownKind {
        /// The key of the field.
        field: String,
        /// Its kind of reference.
        kind: String,
    },
    /// A field was named twice in one write.
    #[error("field {0} is written twice")]
    Repeated(Uuid),
    /// A row holds a value in another column than its field's type keeps:
    /// the field's type was changed under its values.
    #[error("a value of `{field}` is not stored as a {expected}")]
    Stored {
        /// The key of the field.
        field: String,
        /// Its type.
        expected: crate::FieldType,
    },
}
