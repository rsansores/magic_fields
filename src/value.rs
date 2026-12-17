//! The value of a field, one type for the row, the API and the check.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

/// The most characters a text, whatever its field, may have: 512, so that
/// the index of its column holds any text of them (four bytes a character
/// at most, under a B-tree entry's limit of about 2700).
///
/// ```
/// use magic_fields::{Field, Rule, Rules, Value, MAX_TEXT};
/// use uuid::Uuid;
///
/// let notes = Field::new(Uuid::nil(), "notes", Rules::text(10_000));
/// let long = Value::Text("a".repeat(MAX_TEXT + 1));
/// let refused = notes.validate(Some(&long), None).unwrap_err();
/// assert_eq!(refused.rule(), &Rule::TooLong { max: MAX_TEXT as u32 });
/// ```
pub const MAX_TEXT: usize = 512;
/// The most characters an email address may have (RFC 5321's path limit).
///
/// ```
/// use magic_fields::{Field, Rule, Rules, Value, MAX_EMAIL};
/// use uuid::Uuid;
///
/// let mail = Field::new(Uuid::nil(), "mail", Rules::Email);
/// let long = Value::Email(format!("{}@example.com", "a".repeat(MAX_EMAIL)));
/// let refused = mail.validate(Some(&long), None).unwrap_err();
/// assert_eq!(refused.rule(), &Rule::TooLong { max: MAX_EMAIL as u32 });
/// ```
pub const MAX_EMAIL: usize = 254;
/// The most characters a phone number may have, its spaces and signs
/// counted.
///
/// ```
/// use magic_fields::{Field, Rule, Rules, Value, MAX_PHONE};
/// use uuid::Uuid;
///
/// let phone = Field::new(Uuid::nil(), "phone", Rules::Phone);
/// let long = Value::Phone(format!("555 1234{}", " ".repeat(MAX_PHONE)));
/// let refused = phone.validate(Some(&long), None).unwrap_err();
/// assert_eq!(refused.rule(), &Rule::TooLong { max: MAX_PHONE as u32 });
/// ```
pub const MAX_PHONE: usize = 32;
/// The largest integer a field holds: JavaScript's `Number.MAX_SAFE_INTEGER`,
/// so a value reads the same in a browser as in the database. The least is
/// its negative.
///
/// ```
/// use magic_fields::{Field, Rule, Rules, Value, MAX_INTEGER};
/// use uuid::Uuid;
///
/// let hours = Field::new(Uuid::nil(), "hours", Rules::integer());
/// let refused = hours.validate(Some(&Value::Integer(MAX_INTEGER + 1)), None).unwrap_err();
/// assert_eq!(refused.rule(), &Rule::TooLarge { max: Value::Integer(MAX_INTEGER) });
/// ```
pub const MAX_INTEGER: i64 = 9_007_199_254_740_991;
/// The most characters a decimal is written in: 30, of digits, a sign and a
/// point, with a whole part no larger than 2⁹⁶ − 1.
pub(crate) const MAX_DECIMAL_TEXT: usize = 30;
/// The most options a multiple choice may hold, whatever its field says.
///
/// ```
/// assert_eq!(magic_fields::MAX_CHOICES, 64);
/// ```
pub const MAX_CHOICES: usize = 64;
/// The most characters a reference kind's name may have (fewer when the
/// table of values has a long name: `magic_fields_create_values` names a
/// foreign key `<table>_ref_<kind>_fkey`, in PostgreSQL's 63 characters).
///
/// ```
/// assert_eq!(magic_fields::MAX_KIND, 40);
/// ```
pub const MAX_KIND: usize = 40;
/// The most rows a field of several references may hold, whatever its field
/// says.
///
/// ```
/// assert_eq!(magic_fields::MAX_REFERENCES, 64);
/// ```
pub const MAX_REFERENCES: usize = 64;
/// The earliest date a field holds, whatever its bounds: PostgreSQL's
/// first, 24 November 4714 BC (`-4713-11-24`).
///
/// ```
/// use magic_fields::{Field, Rule, Rules, Value, MIN_DATE};
/// use time::macros::date;
/// use uuid::Uuid;
///
/// let since = Field::new(Uuid::nil(), "since", Rules::Date { min: None, max: None });
/// let refused = since.validate(Some(&Value::Date(date!(-5000-01-01))), None).unwrap_err();
/// assert_eq!(refused.rule(), &Rule::TooSmall { min: Value::Date(MIN_DATE) });
/// ```
pub const MIN_DATE: Date = time::macros::date!(-4713 - 11 - 24);
/// The latest date a field holds, whatever its bounds: the last that
/// [`time`] writes in four digits.
///
/// ```
/// assert_eq!(magic_fields::MAX_DATE.year(), 9999);
/// ```
pub const MAX_DATE: Date = time::macros::date!(9999 - 12 - 31);
/// The earliest moment a field holds, whatever its bounds: the first that
/// RFC 3339 writes, in UTC.
///
/// ```
/// assert_eq!(magic_fields::MIN_DATETIME.year(), 0);
/// ```
pub const MIN_DATETIME: OffsetDateTime = time::macros::datetime!(0000-01-01 00:00 UTC);
/// The latest moment a field holds, whatever its bounds: the last that
/// RFC 3339 writes, in UTC, to the microsecond.
///
/// ```
/// assert_eq!(magic_fields::MAX_DATETIME.year(), 9999);
/// ```
pub const MAX_DATETIME: OffsetDateTime = time::macros::datetime!(9999-12-31 23:59:59.999_999 UTC);

/// The type of a field: what its values are, and the column they are kept
/// in.
///
/// ```
/// use magic_fields::FieldType;
///
/// assert_eq!(FieldType::DateTime.as_str(), "datetime");
/// assert_eq!(serde_json::to_string(&FieldType::MultiChoice).unwrap(), "\"multi_choice\"");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(as = FieldType, description = "The type of a custom field: what its values are."))]
#[non_exhaustive]
pub enum FieldType {
    /// Text, as long and in the pattern its field says.
    Text,
    /// A whole number.
    Integer,
    /// A decimal number, exact.
    Decimal,
    /// Yes or no.
    Boolean,
    /// A calendar date, with no time of day.
    Date,
    /// A moment.
    #[serde(rename = "datetime")]
    DateTime,
    /// An email address.
    Email,
    /// A phone number.
    Phone,
    /// One of the field's options.
    Choice,
    /// Some of the field's options.
    MultiChoice,
    /// A row of a table the application declares: a file, a person, a
    /// record of its own.
    Reference,
    /// Some rows of one table the application declares: the photos of an
    /// inspection, the files of a contract.
    MultiReference,
}

impl FieldType {
    /// Its name, as JSON writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Integer => "integer",
            Self::Decimal => "decimal",
            Self::Boolean => "boolean",
            Self::Date => "date",
            Self::DateTime => "datetime",
            Self::Email => "email",
            Self::Phone => "phone",
            Self::Choice => "choice",
            Self::MultiChoice => "multi_choice",
            Self::Reference => "reference",
            Self::MultiReference => "multi_reference",
        }
    }
}

impl std::fmt::Display for FieldType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A row of a table the application declared as a kind of reference
/// ([`Values::reference`](crate::Values::reference)): `user`, `file`, a
/// record of its own.
///
/// ```
/// use magic_fields::Reference;
/// use uuid::Uuid;
///
/// let signer = Reference::new("user", Uuid::nil());
/// assert_eq!(signer.kind(), "user");
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "FieldReference"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(as = FieldReference, description = "A row of a kind the application declares: a file, a person, a record of its own."))]
pub struct Reference {
    /// The kind, as the application declared it.
    #[cfg_attr(
        feature = "utoipa",
        schema(max_length = 40, pattern = "^[a-z][a-z0-9_]*$")
    )]
    kind: String,
    /// The key of the row referenced.
    #[cfg_attr(test, ts(type = "string"))]
    id: Uuid,
}

impl Reference {
    /// The row `id` of the kind `kind`.
    pub fn new(kind: impl Into<String>, id: Uuid) -> Self {
        Self {
            kind: kind.into(),
            id,
        }
    }

    /// The kind of row referenced.
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// The key of the row referenced.
    pub fn id(&self) -> Uuid {
        self.id
    }
}

/// The value a record holds for a field, tagged with its type.
///
/// One type for the row it is read from, the JSON an API carries and the
/// check against the field's definition ([`Field::validate`](crate::Field::validate)).
/// JSON writes it as `{"type": …, "value": …}`: a decimal as a string (so
/// no digit is lost), a date as `YYYY-MM-DD`, a moment as RFC 3339, an
/// option by its id, a reference as `{"kind", "id"}`, several references
/// as a list of them.
///
/// ```
/// use magic_fields::Value;
///
/// let v: Value = serde_json::from_str(r#"{"type": "decimal", "value": "12.50"}"#).unwrap();
/// assert_eq!(v, Value::Decimal("12.50".parse().unwrap()));
/// assert_eq!(serde_json::to_string(&Value::Integer(7)).unwrap(), r#"{"type":"integer","value":7}"#);
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "FieldValue"))]
#[non_exhaustive]
pub enum Value {
    /// A text.
    Text(String),
    /// A whole number.
    Integer(i64),
    /// A decimal number.
    #[serde(with = "decimal")]
    Decimal(#[cfg_attr(test, ts(type = "string"))] Decimal),
    /// Yes or no.
    Boolean(bool),
    /// A calendar date.
    #[serde(with = "date")]
    Date(#[cfg_attr(test, ts(type = "string"))] Date),
    /// A moment, to the microsecond.
    #[serde(rename = "datetime", with = "time::serde::rfc3339")]
    DateTime(#[cfg_attr(test, ts(type = "string"))] OffsetDateTime),
    /// An email address.
    Email(String),
    /// A phone number.
    Phone(String),
    /// The id of the option chosen.
    Choice(#[cfg_attr(test, ts(type = "string"))] Uuid),
    /// The ids of the options chosen, in their order.
    MultiChoice(#[cfg_attr(test, ts(type = "Array<string>"))] Vec<Uuid>),
    /// A row of a table the application declared.
    Reference(Reference),
    /// Rows of one table the application declared, each once, in their
    /// order.
    MultiReference(Vec<Reference>),
}

impl Value {
    /// The type of field the value is of.
    ///
    /// ```
    /// use magic_fields::{FieldType, Value};
    ///
    /// assert_eq!(Value::Boolean(true).field_type(), FieldType::Boolean);
    /// ```
    pub fn field_type(&self) -> FieldType {
        match self {
            Self::Text(_) => FieldType::Text,
            Self::Integer(_) => FieldType::Integer,
            Self::Decimal(_) => FieldType::Decimal,
            Self::Boolean(_) => FieldType::Boolean,
            Self::Date(_) => FieldType::Date,
            Self::DateTime(_) => FieldType::DateTime,
            Self::Email(_) => FieldType::Email,
            Self::Phone(_) => FieldType::Phone,
            Self::Choice(_) => FieldType::Choice,
            Self::MultiChoice(_) => FieldType::MultiChoice,
            Self::Reference(_) => FieldType::Reference,
            Self::MultiReference(_) => FieldType::MultiReference,
        }
    }
}

pub(crate) mod decimal {
    use rust_decimal::Decimal;
    use serde::{de, Deserialize, Deserializer, Serializer};

    /// A bound that may be left out, written as a value is.
    pub(crate) mod option {
        use rust_decimal::Decimal;
        use serde::{Deserialize, Deserializer, Serializer};

        pub(crate) fn serialize<S: Serializer>(
            value: &Option<Decimal>,
            s: S,
        ) -> Result<S::Ok, S::Error> {
            match value {
                Some(value) => super::serialize(value, s),
                None => s.serialize_none(),
            }
        }

        pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
            d: D,
        ) -> Result<Option<Decimal>, D::Error> {
            #[derive(Deserialize)]
            struct Bound(#[serde(with = "super")] Decimal);
            Ok(Option::<Bound>::deserialize(d)?.map(|Bound(value)| value))
        }
    }

    pub(crate) fn serialize<S: Serializer>(value: &Decimal, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(value)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Decimal, D::Error> {
        let text = <std::borrow::Cow<'de, str>>::deserialize(d)?;
        parse(&text).ok_or_else(|| {
            de::Error::invalid_value(de::Unexpected::Str(&text), &"a decimal such as -12.50")
        })
    }

    /// Digits with an optional sign and fraction: no exponent, no spaces,
    /// no `+`, never more digits than a `Decimal` holds.
    fn parse(text: &str) -> Option<Decimal> {
        let digits = text.strip_prefix('-').unwrap_or(text);
        let (whole, fraction) = digits.split_once('.').unwrap_or((digits, "1"));
        let plain = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if !plain(whole) || !plain(fraction) || text.len() > super::MAX_DECIMAL_TEXT {
            return None;
        }
        text.parse().ok()
    }
}

pub(crate) mod date {
    use serde::{de, Deserialize, Deserializer, Serializer};
    use time::{format_description::FormatItem, macros::format_description, Date};

    /// A bound that may be left out, written as a value is.
    pub(crate) mod option {
        use serde::{Deserialize, Deserializer, Serializer};
        use time::Date;

        pub(crate) fn serialize<S: Serializer>(
            value: &Option<Date>,
            s: S,
        ) -> Result<S::Ok, S::Error> {
            match value {
                Some(value) => super::serialize(value, s),
                None => s.serialize_none(),
            }
        }

        pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
            d: D,
        ) -> Result<Option<Date>, D::Error> {
            #[derive(Deserialize)]
            struct Bound(#[serde(with = "super")] Date);
            Ok(Option::<Bound>::deserialize(d)?.map(|Bound(value)| value))
        }
    }

    const FORMAT: &[FormatItem<'static>] = format_description!("[year]-[month]-[day]");

    pub(crate) fn serialize<S: Serializer>(value: &Date, s: S) -> Result<S::Ok, S::Error> {
        let text = value.format(FORMAT).map_err(serde::ser::Error::custom)?;
        s.serialize_str(&text)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Date, D::Error> {
        let text = <std::borrow::Cow<'de, str>>::deserialize(d)?;
        Date::parse(&text, FORMAT).map_err(|_| {
            de::Error::invalid_value(de::Unexpected::Str(&text), &"a date such as 2026-12-15")
        })
    }
}

#[cfg(test)]
mod tests;
