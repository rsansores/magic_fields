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

/// A text that is no value of its field's type ([`Value::from_text`]).
///
/// ```
/// use magic_fields::{FieldType, Value};
///
/// let refused = Value::from_text(FieldType::Integer, "1.5").unwrap_err();
/// assert_eq!(refused.field_type(), FieldType::Integer);
/// assert_eq!(refused.to_string(), "not a value of type integer");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not a value of type {field_type}")]
pub struct Unreadable {
    field_type: FieldType,
}

impl Unreadable {
    /// The type the text was read as.
    pub fn field_type(&self) -> FieldType {
        self.field_type
    }
}

impl Value {
    /// The value of a field of `field_type` that `text` is, as a person
    /// types it: `None` for a blank text, which is no value. What the Vue
    /// package's `fromText` reads, the crate reads, text for text.
    ///
    /// Only the types a person enters as text read one: a text, a whole
    /// number, a decimal, a date, a moment, an email and a phone. The text
    /// is read with the spaces around it trimmed (as JavaScript's `trim`
    /// trims them), and kept as it is for a text, which is not trimmed: a
    /// whole number is digits after an optional `-`, no larger than
    /// [`MAX_INTEGER`]; a decimal is written as JSON writes one (`-12.50`);
    /// a date as `YYYY-MM-DD`, its year in four digits; a moment as RFC
    /// 3339, with its offset (`2026-12-15T09:30:00-06:00`), to the
    /// nanosecond — a moment finer than a microsecond is read, and
    /// [`Field::validate`](crate::Field::validate) refuses it. Any other
    /// text, or a text for a type that does not read one, is
    /// [`Unreadable`]. What the value may be beyond its type — its bounds,
    /// its pattern — is its field's to check.
    ///
    /// ```
    /// use magic_fields::{FieldType, Value};
    ///
    /// assert_eq!(Value::from_text(FieldType::Integer, " 42 "), Ok(Some(Value::Integer(42))));
    /// assert_eq!(Value::from_text(FieldType::Decimal, "12.50"), Ok(Some(Value::Decimal("12.50".parse().unwrap()))));
    /// assert_eq!(Value::from_text(FieldType::Text, "  "), Ok(None));
    /// assert!(Value::from_text(FieldType::Date, "2026-02-30").is_err());
    /// assert!(Value::from_text(FieldType::Boolean, "true").is_err());
    /// ```
    pub fn from_text(field_type: FieldType, text: &str) -> Result<Option<Self>, Unreadable> {
        let unreadable = Unreadable { field_type };
        let read_as_text = matches!(
            field_type,
            FieldType::Text
                | FieldType::Integer
                | FieldType::Decimal
                | FieldType::Date
                | FieldType::DateTime
                | FieldType::Email
                | FieldType::Phone
        );
        if !read_as_text {
            return Err(unreadable);
        }
        let trimmed = text.trim_matches(is_js_space);
        if trimmed.is_empty() {
            return Ok(None);
        }
        let value = match field_type {
            FieldType::Text => Some(Self::Text(text.to_owned())),
            FieldType::Email => Some(Self::Email(trimmed.to_owned())),
            FieldType::Phone => Some(Self::Phone(trimmed.to_owned())),
            FieldType::Integer => integer_of(trimmed).map(Self::Integer),
            FieldType::Decimal => decimal::parse(trimmed).map(Self::Decimal),
            FieldType::Date => date_of(trimmed).map(Self::Date),
            FieldType::DateTime => moment_of(trimmed).map(Self::DateTime),
            _ => None,
        };
        value.map(Some).ok_or(unreadable)
    }
}

/// Whether JavaScript's `String.prototype.trim` trims `c`: its white space
/// and line terminators, which are not quite Rust's (`U+FEFF` is one, `U+0085`
/// is not).
fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{B}' | '\u{C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// Digits after an optional `-`, within [`MAX_INTEGER`] either way.
fn integer_of(text: &str) -> Option<i64> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse::<i64>()
        .ok()
        .filter(|n| n.unsigned_abs() <= MAX_INTEGER as u64)
}

/// `YYYY-MM-DD`, its year in four digits, a day of the calendar.
fn date_of(text: &str) -> Option<Date> {
    let b = text.as_bytes();
    let shaped = b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && [0, 1, 2, 3, 5, 6, 8, 9]
            .iter()
            .all(|&i| b[i].is_ascii_digit());
    if !shaped {
        return None;
    }
    let number = |range: std::ops::Range<usize>| text[range].parse::<u16>().ok();
    let month = time::Month::try_from(u8::try_from(number(5..7)?).ok()?).ok()?;
    let day = u8::try_from(number(8..10)?).ok()?;
    Date::from_calendar_date(i32::from(number(0..4)?), month, day).ok()
}

/// An RFC 3339 moment: a date, `T`, the time to the second with up to nine
/// digits of fraction, and `Z` or an offset of hours and minutes.
fn moment_of(text: &str) -> Option<OffsetDateTime> {
    static MOMENT: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let moment = MOMENT.get_or_init(|| {
        regex::Regex::new(
            r"^([0-9]{4}-[0-9]{2}-[0-9]{2})[Tt]([0-9]{2}):([0-9]{2}):([0-9]{2})(?:\.([0-9]{1,9}))?(?:[Zz]|([+-])([0-9]{2}):([0-9]{2}))$",
        )
        .expect("the pattern of a moment compiles")
    });
    let parts = moment.captures(text)?;
    let number = |i: usize| {
        parts
            .get(i)
            .map_or(Some(0), |m| m.as_str().parse::<u8>().ok())
    };
    let date = date_of(&parts[1])?;
    let fraction = parts.get(5).map_or("", |m| m.as_str());
    let nanos = format!("{fraction:0<9}").parse::<u32>().ok()?;
    let time = time::Time::from_hms_nano(number(2)?, number(3)?, number(4)?, nanos).ok()?;
    let sign = if parts.get(6).is_some_and(|m| m.as_str() == "-") {
        -1
    } else {
        1
    };
    let (hours, minutes) = (number(7)?, number(8)?);
    if hours > 23 || minutes > 59 {
        return None;
    }
    let offset = time::UtcOffset::from_hms(
        sign * i8::try_from(hours).ok()?,
        sign * i8::try_from(minutes).ok()?,
        0,
    )
    .ok()?;
    Some(time::PrimitiveDateTime::new(date, time).assume_offset(offset))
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
    pub(crate) fn parse(text: &str) -> Option<Decimal> {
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
