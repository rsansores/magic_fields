//! What a field is: its key, whether it is required, and the rules of its
//! type.

use std::sync::Arc;

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::value::{
    FieldType, MAX_CHOICES, MAX_DATE, MAX_DATETIME, MAX_EMAIL, MAX_INTEGER, MAX_PHONE,
    MAX_REFERENCES, MAX_TEXT, MIN_DATE, MIN_DATETIME,
};
use crate::{Refused, Rule, Value};

/// The most characters a field's key may have: a longer one is a
/// definition's problem ([`Field::problems`]).
///
/// ```
/// use magic_fields::{Field, ProblemName, Rules, MAX_KEY};
/// use uuid::Uuid;
///
/// let long = Field::new(Uuid::nil(), "a".repeat(MAX_KEY + 1), Rules::Boolean);
/// assert_eq!(long.problems()[0].problem(), ProblemName::TooLong);
/// ```
pub const MAX_KEY: usize = 255;
/// The most options a choice or a multiple choice may offer, archived ones
/// included; more are a definition's problem ([`Field::problems`]), and a
/// field that has them is read and checks its values all the same.
///
/// ```
/// use magic_fields::{Choice, Field, ProblemName, Rules, MAX_OPTIONS};
/// use uuid::Uuid;
///
/// let offered = (0..=MAX_OPTIONS as u128).map(|n| Choice::new(Uuid::from_u128(n)));
/// let long = Field::new(Uuid::nil(), "town", Rules::choice(offered));
/// assert_eq!(long.problems()[0].problem(), ProblemName::TooLong);
/// ```
pub const MAX_OPTIONS: usize = 1000;
/// The most characters a pattern's source may have.
///
/// ```
/// use magic_fields::{Pattern, PatternError, MAX_PATTERN};
///
/// assert_eq!(Pattern::new(&"a".repeat(MAX_PATTERN + 1)), Err(PatternError::TooLong));
/// ```
pub const MAX_PATTERN: usize = 1000;
/// The most memory, in bytes, a compiled pattern may take: a pattern is
/// written by a person using the application, and one that compiles to a
/// huge automaton is refused rather than run.
///
/// ```
/// use magic_fields::{Pattern, PatternError};
///
/// assert_eq!(Pattern::new(r"\w{1000}\w{1000}"), Err(PatternError::TooBig));
/// ```
pub const PATTERN_SIZE_LIMIT: usize = 256 * 1024;

/// A field a record may hold a value for, as the application defines it.
///
/// The application owns its definitions — their table, their labels, their
/// order, their versions — and builds a `Field` of each when it reads them
/// ([`Definitions`](crate::Definitions)). The crate needs only what checks a
/// value and decodes a row: the field's id, its key, whether it is
/// required, and its [`Rules`].
///
/// ```
/// use magic_fields::{Field, Rules, Value};
/// use uuid::Uuid;
///
/// let plate = Field::new(Uuid::nil(), "plate", Rules::text(10)).required(true);
/// assert!(plate.validate(Some(&Value::Text("ABC-123".into())), None).is_ok());
/// assert!(plate.validate(None, None).is_err());
/// ```
///
/// JSON writes it as its id, key and whether it is required, beside its
/// rules tagged by type — what an application hands a form that checks a
/// value before it is sent (the Vue package does, rule for rule):
///
/// ```
/// use magic_fields::{Field, Rules};
/// use uuid::Uuid;
///
/// let plate = Field::new(Uuid::nil(), "plate", Rules::text(10)).required(true);
/// let json = serde_json::to_string(&plate).unwrap();
/// assert_eq!(
///     json,
///     r#"{"id":"00000000-0000-0000-0000-000000000000","key":"plate","required":true,"type":"text","max_length":10}"#,
/// );
/// assert_eq!(serde_json::from_str::<Field>(&json).unwrap(), plate);
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Field {
    /// Its id: the key of its row in the application's definitions.
    #[cfg_attr(test, ts(type = "string"))]
    id: Uuid,
    /// The name a refusal and an integration know it by.
    key: String,
    /// Whether a record may not be without a value for it.
    #[serde(default)]
    #[cfg_attr(test, ts(optional = nullable))]
    required: bool,
    /// The rules of its type, tagged by it.
    #[serde(flatten)]
    #[cfg_attr(test, ts(flatten))]
    rules: Rules,
}

impl Field {
    /// The field `id`, read by the application as `key`, not required.
    pub fn new(id: Uuid, key: impl Into<String>, rules: Rules) -> Self {
        Self {
            id,
            key: key.into(),
            required: false,
            rules,
        }
    }

    /// Whether a record may not be without a value for it.
    ///
    /// It is checked when the field is validated, so for the fields a
    /// write names ([`Values::write`](crate::Values::write)): an
    /// application creating a record writes every required field, and a
    /// field a write leaves out keeps what the record holds.
    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Its id: the key of its row in the application's definitions.
    pub fn id(&self) -> Uuid {
        self.id
    }

    /// The name a refusal and an integration know it by.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Whether a record may not be without a value for it.
    pub fn is_required(&self) -> bool {
        self.required
    }

    /// The rules of its type.
    pub fn rules(&self) -> &Rules {
        &self.rules
    }

    /// Its type.
    pub fn field_type(&self) -> FieldType {
        self.rules.field_type()
    }

    /// What the definition lacks or contradicts, in the order the Vue
    /// package's `definitionProblems` says them: a key, its bounds in order
    /// and within what the crate holds, an option offered and none twice (not
    /// looked for among more than [`MAX_OPTIONS`](crate::MAX_OPTIONS)), a
    /// kind. The crate takes a field with any of these and checks values
    /// against it as it is — a text whose least is more than its most takes
    /// no value — so an application checks them before it saves a
    /// definition.
    ///
    /// A pattern or a bound that does not read is no `Field` at all: it is
    /// refused when the definition is read ([`Pattern::new`], the JSON of a
    /// bound), so the package's `bad_pattern` and `bad_bound` are not
    /// among these.
    ///
    /// ```
    /// use magic_fields::{Field, ProblemName, Rules, SettingName};
    /// use uuid::Uuid;
    ///
    /// let size = Rules::Text { min_length: Some(10), max_length: Some(3), pattern: None };
    /// let problems = Field::new(Uuid::nil(), "Size", size).problems();
    /// assert_eq!(problems.len(), 2);
    /// assert_eq!((problems[0].setting(), problems[0].problem()), (SettingName::Key, ProblemName::BadKey));
    /// assert_eq!(
    ///     (problems[1].setting(), problems[1].problem()),
    ///     (SettingName::MinLength, ProblemName::MinAboveMax),
    /// );
    /// assert!(Field::new(Uuid::nil(), "size", Rules::text(3)).problems().is_empty());
    /// ```
    pub fn problems(&self) -> Vec<DefinitionProblem> {
        let mut found = Problems(Vec::new());
        if self.key.is_empty() {
            found.add(SettingName::Key, ProblemName::NoKey);
        } else if !is_name(&self.key) {
            found.add(SettingName::Key, ProblemName::BadKey);
        } else if self.key.len() > MAX_KEY {
            found.too_long(SettingName::Key, MAX_KEY);
        }
        match &self.rules {
            Rules::Text {
                min_length,
                max_length,
                ..
            } => {
                for (setting, length) in [
                    (SettingName::MinLength, min_length),
                    (SettingName::MaxLength, max_length),
                ] {
                    if length.is_some_and(|n| n as usize > MAX_TEXT) {
                        found.too_long(setting, MAX_TEXT);
                    }
                }
                found.in_order(SettingName::MinLength, *min_length, *max_length);
            }
            Rules::Integer { min, max } => found.in_order(SettingName::Min, *min, *max),
            Rules::Decimal { min, max, .. } => found.in_order(SettingName::Min, *min, *max),
            Rules::Date { min, max } => found.in_order(SettingName::Min, *min, *max),
            Rules::DateTime { min, max } => {
                // Compared to the microsecond, as the package reads a moment.
                let micros = |t: &OffsetDateTime| t.unix_timestamp_nanos().div_euclid(1000);
                found.in_order(
                    SettingName::Min,
                    min.as_ref().map(micros),
                    max.as_ref().map(micros),
                );
            }
            Rules::Choice { options } => found.options(options),
            Rules::MultiChoice { options, min, max } => {
                found.options(options);
                found.counts((*min, *max), MAX_CHOICES);
            }
            Rules::Reference { kind } => found.kind(kind),
            Rules::MultiReference { kind, min, max } => {
                found.kind(kind);
                found.counts((*min, *max), MAX_REFERENCES);
            }
            Rules::Boolean | Rules::Email | Rules::Phone => {}
        }
        found.0
    }

    /// Checks `value`, the value a record is to hold for the field (`None`:
    /// none), against its definition.
    ///
    /// `held` is the value the record holds now, if any: an option archived
    /// since it was chosen is refused for a new value and kept in one the
    /// record already held. Whether a referenced row exists is the foreign
    /// key's to say, when the value is written
    /// ([`Rule::ReferenceNotFound`]).
    ///
    /// ```
    /// use magic_fields::{Choice, Field, Rule, Rules, Value};
    /// use uuid::Uuid;
    ///
    /// let old = Uuid::from_u128(1);
    /// let size = Field::new(Uuid::nil(), "size", Rules::choice([Choice::archived(old)]));
    /// let chosen = Value::Choice(old);
    ///
    /// let refused = size.validate(Some(&chosen), None).unwrap_err();
    /// assert_eq!(refused.field(), "size");
    /// assert_eq!(refused.rule(), &Rule::ArchivedChoice { id: old });
    /// assert!(size.validate(Some(&chosen), Some(&chosen)).is_ok());
    /// ```
    pub fn validate(&self, value: Option<&Value>, held: Option<&Value>) -> Result<(), Refused> {
        let Some(value) = value else {
            return if self.required {
                Err(self.refuse(Rule::Required))
            } else {
                Ok(())
            };
        };
        self.check(value, held).map_err(|rule| self.refuse(rule))
    }

    pub(crate) fn refuse(&self, rule: Rule) -> Refused {
        Refused::new(self.key.clone(), rule)
    }

    fn check(&self, value: &Value, held: Option<&Value>) -> Result<(), Rule> {
        let wrong = || Rule::WrongType {
            expected: self.field_type(),
            got: value.field_type(),
        };
        match (&self.rules, value) {
            (
                Rules::Text {
                    min_length,
                    max_length,
                    pattern,
                },
                Value::Text(text),
            ) => {
                length_of(text, *min_length, *max_length)?;
                match pattern {
                    Some(pattern) if !pattern.regex.is_match(text) => Err(Rule::Pattern),
                    _ => Ok(()),
                }
            }
            (Rules::Integer { min, max }, Value::Integer(n)) => {
                let min = min.map_or(-MAX_INTEGER, |min| min.max(-MAX_INTEGER));
                let max = max.map_or(MAX_INTEGER, |max| max.min(MAX_INTEGER));
                range(*n, Some(min), Some(max)).map_err(|bound| bound.rule(|n| Value::Integer(*n)))
            }
            (Rules::Decimal { min, max, scale }, Value::Decimal(n)) => {
                if let Some(scale) = scale {
                    if n.normalize().scale() > *scale {
                        return Err(Rule::TooManyDecimals { scale: *scale });
                    }
                }
                range(*n, *min, *max).map_err(|bound| bound.rule(|n| Value::Decimal(*n)))
            }
            (Rules::Boolean, Value::Boolean(_)) => Ok(()),
            (Rules::Date { min, max }, Value::Date(d)) => range(*d, Some(MIN_DATE), Some(MAX_DATE))
                .and_then(|()| range(*d, *min, *max))
                .map_err(|bound| bound.rule(|d| Value::Date(*d))),
            (Rules::DateTime { min, max }, Value::DateTime(t)) => {
                if t.nanosecond() % 1000 != 0 {
                    return Err(Rule::TooPrecise);
                }
                range(*t, Some(MIN_DATETIME), Some(MAX_DATETIME))
                    .and_then(|()| range(*t, *min, *max))
                    .map_err(|bound| bound.rule(|t| Value::DateTime(*t)))
            }
            (Rules::Email, Value::Email(text)) => {
                length_of(text, None, Some(MAX_EMAIL as u32))?;
                looks_like_email(text).then_some(()).ok_or(Rule::NotEmail)
            }
            (Rules::Phone, Value::Phone(text)) => {
                length_of(text, None, Some(MAX_PHONE as u32))?;
                looks_like_phone(text).then_some(()).ok_or(Rule::NotPhone)
            }
            (Rules::Choice { options }, Value::Choice(id)) => {
                offered(options, *id, held, |held| held == &Value::Choice(*id))
            }
            (Rules::MultiChoice { options, min, max }, Value::MultiChoice(ids)) => {
                count_of(
                    ids.len(),
                    (*min, *max, MAX_CHOICES),
                    |min| Rule::TooFewChoices { min },
                    |max| Rule::TooManyChoices { max },
                )?;
                for (i, id) in ids.iter().enumerate() {
                    if ids[..i].contains(id) {
                        return Err(Rule::RepeatedChoice { id: *id });
                    }
                    offered(
                        options,
                        *id,
                        held,
                        |held| matches!(held, Value::MultiChoice(held) if held.contains(id)),
                    )?;
                }
                Ok(())
            }
            (Rules::Reference { kind }, Value::Reference(reference)) => of_kind(kind, reference),
            (Rules::MultiReference { kind, min, max }, Value::MultiReference(references)) => {
                count_of(
                    references.len(),
                    (*min, *max, MAX_REFERENCES),
                    |min| Rule::TooFewReferences { min },
                    |max| Rule::TooManyReferences { max },
                )?;
                for (i, reference) in references.iter().enumerate() {
                    if references[..i].iter().any(|r| r.id() == reference.id()) {
                        return Err(Rule::RepeatedReference { id: reference.id() });
                    }
                    of_kind(kind, reference)?;
                }
                Ok(())
            }
            _ => Err(wrong()),
        }
    }
}

/// The rules of a field's type: what a value of it may be.
///
/// Each type is one variant; a bound left `None` is no bound, though no
/// text is ever longer than [`MAX_TEXT`](crate::MAX_TEXT) characters and no
/// integer larger than [`MAX_INTEGER`](crate::MAX_INTEGER) either way.
///
/// ```
/// use magic_fields::{FieldType, Rules};
///
/// let price = Rules::Decimal { min: Some(0.into()), max: None, scale: Some(2) };
/// assert_eq!(price.field_type(), FieldType::Decimal);
/// ```
///
/// JSON writes them tagged by the type, as a [`Value`] is, each bound left
/// out when there is none, and each bound written as a value of the type
/// is (a decimal as a string, a date as `YYYY-MM-DD`, a moment as RFC
/// 3339):
///
/// ```
/// use magic_fields::Rules;
///
/// let price = Rules::Decimal { min: Some(0.into()), max: None, scale: Some(2) };
/// assert_eq!(
///     serde_json::to_string(&price).unwrap(),
///     r#"{"type":"decimal","min":"0","scale":2}"#,
/// );
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "FieldRules"))]
#[non_exhaustive]
pub enum Rules {
    /// Text.
    Text {
        /// The fewest characters it may have.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        min_length: Option<u32>,
        /// The most characters it may have.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        max_length: Option<u32>,
        /// What it must match, somewhere in it unless the pattern is
        /// anchored (`^…$`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional, type = "string"))]
        pattern: Option<Pattern>,
    },
    /// A whole number.
    Integer {
        /// The smallest it may be.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        min: Option<i64>,
        /// The largest it may be.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        max: Option<i64>,
    },
    /// A decimal number.
    Decimal {
        /// The smallest it may be.
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "crate::value::decimal::option"
        )]
        #[cfg_attr(test, ts(optional, type = "string"))]
        min: Option<Decimal>,
        /// The largest it may be.
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "crate::value::decimal::option"
        )]
        #[cfg_attr(test, ts(optional, type = "string"))]
        max: Option<Decimal>,
        /// The most digits it may have after the point, trailing zeros not
        /// counted.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        scale: Option<u32>,
    },
    /// Yes or no.
    Boolean,
    /// A calendar date.
    Date {
        /// The earliest it may be.
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "crate::value::date::option"
        )]
        #[cfg_attr(test, ts(optional, type = "string"))]
        min: Option<Date>,
        /// The latest it may be.
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "crate::value::date::option"
        )]
        #[cfg_attr(test, ts(optional, type = "string"))]
        max: Option<Date>,
    },
    /// A moment.
    #[serde(rename = "datetime")]
    DateTime {
        /// The earliest it may be.
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "time::serde::rfc3339::option"
        )]
        #[cfg_attr(test, ts(optional, type = "string"))]
        min: Option<OffsetDateTime>,
        /// The latest it may be.
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "time::serde::rfc3339::option"
        )]
        #[cfg_attr(test, ts(optional, type = "string"))]
        max: Option<OffsetDateTime>,
    },
    /// An email address: something, an `@`, and a host with a dot, with no
    /// space anywhere.
    Email,
    /// A phone number: 7 to 15 digits, and nothing else but spaces and
    /// `+-().`.
    Phone,
    /// One of `options`.
    Choice {
        /// The options of the field, archived ones included.
        options: Vec<Choice>,
    },
    /// Some of `options`, each once.
    MultiChoice {
        /// The options of the field, archived ones included.
        options: Vec<Choice>,
        /// The fewest it may hold.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        min: Option<u32>,
        /// The most it may hold, never more than
        /// [`MAX_CHOICES`](crate::MAX_CHOICES).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        max: Option<u32>,
    },
    /// A row of the kind of reference `kind`.
    Reference {
        /// The kind, as the application declared it
        /// ([`Values::reference`](crate::Values::reference)).
        kind: String,
    },
    /// Rows of the kind of reference `kind`, each once.
    MultiReference {
        /// The kind, as the application declared it
        /// ([`Values::reference`](crate::Values::reference)).
        kind: String,
        /// The fewest it may hold.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        min: Option<u32>,
        /// The most it may hold, never more than
        /// [`MAX_REFERENCES`](crate::MAX_REFERENCES).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        max: Option<u32>,
    },
}

impl Rules {
    /// Text of at most `max_length` characters, with no other rule.
    pub fn text(max_length: u32) -> Self {
        Self::Text {
            min_length: None,
            max_length: Some(max_length),
            pattern: None,
        }
    }

    /// A whole number, with no bound.
    pub fn integer() -> Self {
        Self::Integer {
            min: None,
            max: None,
        }
    }

    /// A decimal number, with no bound.
    pub fn decimal() -> Self {
        Self::Decimal {
            min: None,
            max: None,
            scale: None,
        }
    }

    /// One of `options`.
    pub fn choice(options: impl IntoIterator<Item = Choice>) -> Self {
        Self::Choice {
            options: options.into_iter().collect(),
        }
    }

    /// Any number of `options`, from one up.
    pub fn multi_choice(options: impl IntoIterator<Item = Choice>) -> Self {
        Self::MultiChoice {
            options: options.into_iter().collect(),
            min: None,
            max: None,
        }
    }

    /// A row of the kind `kind`.
    pub fn reference(kind: impl Into<String>) -> Self {
        Self::Reference { kind: kind.into() }
    }

    /// Rows of the kind `kind`, from one up to `max`.
    ///
    /// ```
    /// use magic_fields::{Field, Reference, Rule, Rules, Value};
    /// use uuid::Uuid;
    ///
    /// let photos = Field::new(Uuid::nil(), "photos", Rules::multi_reference("file", 2));
    /// let three = Value::MultiReference(
    ///     (1..=3).map(|n| Reference::new("file", Uuid::from_u128(n))).collect(),
    /// );
    /// let refused = photos.validate(Some(&three), None).unwrap_err();
    /// assert_eq!(refused.rule(), &Rule::TooManyReferences { max: 2 });
    /// ```
    pub fn multi_reference(kind: impl Into<String>, max: u32) -> Self {
        Self::MultiReference {
            kind: kind.into(),
            min: None,
            max: Some(max),
        }
    }

    /// The type these are the rules of.
    pub fn field_type(&self) -> FieldType {
        match self {
            Self::Text { .. } => FieldType::Text,
            Self::Integer { .. } => FieldType::Integer,
            Self::Decimal { .. } => FieldType::Decimal,
            Self::Boolean => FieldType::Boolean,
            Self::Date { .. } => FieldType::Date,
            Self::DateTime { .. } => FieldType::DateTime,
            Self::Email => FieldType::Email,
            Self::Phone => FieldType::Phone,
            Self::Choice { .. } => FieldType::Choice,
            Self::MultiChoice { .. } => FieldType::MultiChoice,
            Self::Reference { .. } => FieldType::Reference,
            Self::MultiReference { .. } => FieldType::MultiReference,
        }
    }
}

/// An option of a choice: its id, and whether it is archived — kept in the
/// values that chose it, offered for no new one. Its label and its order
/// are the application's.
///
/// ```
/// use magic_fields::Choice;
/// use uuid::Uuid;
///
/// assert!(Choice::archived(Uuid::nil()).is_archived());
/// assert!(!Choice::new(Uuid::nil()).is_archived());
/// assert_eq!(
///     serde_json::to_string(&Choice::archived(Uuid::nil())).unwrap(),
///     r#"{"id":"00000000-0000-0000-0000-000000000000","archived":true}"#,
/// );
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "FieldChoice"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(as = FieldChoice, description = "An option of a custom field whose value is one or more of its options: its id, and whether it is archived. Its label and its place among the others are the application's."))]
pub struct Choice {
    /// Its id: the key of its row in the application's options.
    #[cfg_attr(test, ts(type = "string"))]
    id: Uuid,
    /// Whether it is offered for no new value.
    #[serde(default)]
    #[cfg_attr(feature = "utoipa", schema(default = false))]
    #[cfg_attr(test, ts(optional = nullable))]
    archived: bool,
}

impl Choice {
    /// The option `id`, offered.
    pub fn new(id: Uuid) -> Self {
        Self {
            id,
            archived: false,
        }
    }

    /// The option `id`, archived.
    pub fn archived(id: Uuid) -> Self {
        Self { id, archived: true }
    }

    /// Its id: the key of its row in the application's options.
    pub fn id(&self) -> Uuid {
        self.id
    }

    /// Whether it is offered for no new value.
    pub fn is_archived(&self) -> bool {
        self.archived
    }
}

/// A text field's pattern, compiled once, of at most
/// [`MAX_PATTERN`](crate::MAX_PATTERN) characters and
/// [`PATTERN_SIZE_LIMIT`](crate::PATTERN_SIZE_LIMIT) bytes compiled, with no
/// U+0000, which PostgreSQL keeps in no text.
///
/// A pattern is the input of a person using the application, so its size
/// is bounded; matching is linear in the text (the
/// [`regex`](https://docs.rs/regex) crate), never backtracking. The
/// application compiles it when it reads the definition, and keeps the
/// field rather than compiling it again for every value.
///
/// ```
/// use magic_fields::Pattern;
///
/// let plate = Pattern::new("^[A-Z]{3}-[0-9]{3}$").unwrap();
/// assert_eq!(plate.as_str(), "^[A-Z]{3}-[0-9]{3}$");
/// assert!(Pattern::new("(").is_err());
/// ```
///
/// JSON writes it as written, and reads it compiling it:
///
/// ```
/// use magic_fields::Pattern;
///
/// let plate: Pattern = serde_json::from_str(r#""^[A-Z]{3}$""#).unwrap();
/// assert_eq!(serde_json::to_string(&plate).unwrap(), r#""^[A-Z]{3}$""#);
/// assert!(serde_json::from_str::<Pattern>(r#""(""#).is_err());
/// ```
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Pattern {
    regex: Arc<regex::Regex>,
}

impl Pattern {
    /// Compiles `source`, or says why it cannot be a pattern.
    pub fn new(source: &str) -> Result<Self, PatternError> {
        if source.chars().count() > MAX_PATTERN {
            return Err(PatternError::TooLong);
        }
        if source.contains('\0') {
            return Err(PatternError::Syntax(
                "it holds U+0000, which PostgreSQL keeps in no text".into(),
            ));
        }
        regex::RegexBuilder::new(source)
            .size_limit(PATTERN_SIZE_LIMIT)
            .build()
            .map(|regex| Self {
                regex: Arc::new(regex),
            })
            .map_err(|e| match e {
                regex::Error::CompiledTooBig(_) => PatternError::TooBig,
                e => PatternError::Syntax(e.to_string()),
            })
    }

    /// The pattern as written.
    pub fn as_str(&self) -> &str {
        self.regex.as_str()
    }

    /// Whether `text` matches it.
    pub fn is_match(&self, text: &str) -> bool {
        self.regex.is_match(text)
    }
}

impl From<Pattern> for String {
    fn from(pattern: Pattern) -> Self {
        pattern.as_str().to_owned()
    }
}

impl TryFrom<String> for Pattern {
    type Error = PatternError;

    fn try_from(source: String) -> Result<Self, Self::Error> {
        Self::new(&source)
    }
}

impl PartialEq for Pattern {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

/// Why a text cannot be a [`Pattern`].
///
/// ```
/// use magic_fields::{Pattern, PatternError};
///
/// assert!(matches!(Pattern::new("[a-"), Err(PatternError::Syntax(_))));
/// assert!(matches!(Pattern::new("a\0"), Err(PatternError::Syntax(_))));
/// ```
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PatternError {
    /// It has more than [`MAX_PATTERN`](crate::MAX_PATTERN) characters.
    #[error("a pattern has at most {MAX_PATTERN} characters")]
    TooLong,
    /// Compiled, it would take more than
    /// [`PATTERN_SIZE_LIMIT`](crate::PATTERN_SIZE_LIMIT) bytes.
    #[error("the pattern is too large once compiled")]
    TooBig,
    /// It is no regular expression, or holds U+0000; the text says where and
    /// why.
    #[error("not a pattern: {0}")]
    Syntax(String),
}

/// What a definition lacks or contradicts ([`Field::problems`]): the setting
/// it is about, what is wrong with it, and, for a setting that is too much,
/// the most it may be.
///
/// JSON writes it as the Vue package's `DefinitionProblem` is written, the
/// most left out when there is none:
///
/// ```
/// use magic_fields::{Field, Rules};
/// use uuid::Uuid;
///
/// let notes = Field::new(Uuid::nil(), "notes", Rules::text(1000));
/// assert_eq!(
///     serde_json::to_string(&notes.problems()).unwrap(),
///     r#"[{"setting":"max_length","problem":"too_long","max":512}]"#,
/// );
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(as = FieldDefinitionProblem, description = "What a custom field's definition lacks or contradicts: the setting it is about, what is wrong with it, and for a setting that is too much, the most it may be."))]
pub struct DefinitionProblem {
    /// The setting it is about.
    setting: SettingName,
    /// What is wrong with it.
    problem: ProblemName,
    /// The most the setting may be, for a setting that is too much
    /// (`too_long`): one of the crate's limits.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "utoipa", schema(nullable = false, maximum = 1000))]
    // the largest limit: a test holds it
    max: Option<u32>,
}

impl DefinitionProblem {
    /// The setting it is about.
    pub fn setting(&self) -> SettingName {
        self.setting
    }

    /// What is wrong with it.
    pub fn problem(&self) -> ProblemName {
        self.problem
    }

    /// The most the setting may be, for one that is too much
    /// ([`ProblemName::TooLong`]).
    pub fn max(&self) -> Option<u32> {
        self.max
    }
}

/// The setting of a definition a [`DefinitionProblem`] is about: its key,
/// or one of its rules, named as JSON names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(as = FieldSettingName, description = "The setting of a custom field's definition a problem is about, as the definition's JSON names it: `key`; a text's `min_length` or `max_length`; `min` or `max`, of a value or of how many options or rows it holds; a choice's `options`; a reference's `kind`."))]
#[non_exhaustive]
pub enum SettingName {
    /// The field's key.
    Key,
    /// A text's fewest characters.
    MinLength,
    /// A text's most characters.
    MaxLength,
    /// The least a value may be, or the fewest options or rows it may hold.
    Min,
    /// The most a value may be, or the most options or rows it may hold.
    Max,
    /// A choice's options.
    Options,
    /// A reference's kind.
    Kind,
}

/// What is wrong with a setting of a definition ([`DefinitionProblem`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(as = FieldProblemName, description = "What is wrong with a setting of a custom field's definition: `no_key`, the key is empty; `bad_key`, it is not lowercase letters, digits and `_` led by a letter; `min_above_max`, the least is more than the most; `too_long`, the setting is more than is held at all (its `max`); `no_options`, a choice offers none, or only archived ones; `repeated_option`, an option is there twice; `no_kind`, a reference has no kind; `bad_kind`, the kind is not a name of at most 40 characters."))]
#[non_exhaustive]
pub enum ProblemName {
    /// The key is empty.
    NoKey,
    /// The key is not lowercase letters, digits and `_`, starting with a
    /// letter.
    BadKey,
    /// The least is more than the most.
    MinAboveMax,
    /// The setting is more than the crate holds: the most is
    /// [`DefinitionProblem::max`].
    TooLong,
    /// A choice offers no option: none, or all archived.
    NoOptions,
    /// An option is there twice.
    RepeatedOption,
    /// A reference has no kind.
    NoKind,
    /// The kind is not lowercase letters, digits and `_`, starting with a
    /// letter, of at most [`MAX_KIND`](crate::MAX_KIND) characters.
    BadKind,
}

/// The problems found so far, in their order.
struct Problems(Vec<DefinitionProblem>);

impl Problems {
    fn add(&mut self, setting: SettingName, problem: ProblemName) {
        self.0.push(DefinitionProblem {
            setting,
            problem,
            max: None,
        });
    }

    fn too_long(&mut self, setting: SettingName, most: usize) {
        self.0.push(DefinitionProblem {
            setting,
            problem: ProblemName::TooLong,
            max: Some(u32::try_from(most).unwrap_or(u32::MAX)),
        });
    }

    /// The least after the most, said of `setting`.
    fn in_order<T: PartialOrd>(&mut self, setting: SettingName, min: Option<T>, max: Option<T>) {
        if let (Some(min), Some(max)) = (min, max) {
            if min > max {
                self.add(setting, ProblemName::MinAboveMax);
            }
        }
    }

    /// A list's `min` and `max`: each no more than `limit`, in order.
    fn counts(&mut self, (min, max): (Option<u32>, Option<u32>), limit: usize) {
        for (setting, count) in [(SettingName::Min, min), (SettingName::Max, max)] {
            if count.is_some_and(|n| n as usize > limit) {
                self.too_long(setting, limit);
            }
        }
        self.in_order(SettingName::Min, min, max);
    }

    /// Over the most there may be, and then no further: each is looked for
    /// among all those before it.
    fn options(&mut self, options: &[Choice]) {
        if options.len() > MAX_OPTIONS {
            return self.too_long(SettingName::Options, MAX_OPTIONS);
        }
        if options.iter().all(|o| o.archived) {
            self.add(SettingName::Options, ProblemName::NoOptions);
        }
        if (1..options.len()).any(|i| options[..i].iter().any(|o| o.id == options[i].id)) {
            self.add(SettingName::Options, ProblemName::RepeatedOption);
        }
    }

    fn kind(&mut self, kind: &str) {
        if kind.is_empty() {
            self.add(SettingName::Kind, ProblemName::NoKind);
        } else if !is_name(kind) || kind.chars().count() > crate::MAX_KIND {
            self.add(SettingName::Kind, ProblemName::BadKind);
        }
    }
}

/// Lowercase letters, digits and `_`, starting with a letter.
fn is_name(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_lowercase())
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Checks a text's length against the field's bounds, its most never more
/// than [`MAX_TEXT`], and that the database can hold it: PostgreSQL keeps
/// no U+0000 in a text.
fn length_of(text: &str, min: Option<u32>, max: Option<u32>) -> Result<(), Rule> {
    let length = text.chars().count();
    let max = max.map_or(MAX_TEXT as u32, |max| max.min(MAX_TEXT as u32));
    match min {
        _ if length == 0 => Err(Rule::Empty),
        _ if length > max as usize => Err(Rule::TooLong { max }),
        Some(min) if length < min as usize => Err(Rule::TooShort { min }),
        _ if text.contains('\0') => Err(Rule::NulCharacter),
        _ => Ok(()),
    }
}

enum Bound<T> {
    Below(T),
    Above(T),
}

impl<T> Bound<T> {
    fn rule(self, value: impl Fn(&T) -> Value) -> Rule {
        match self {
            Self::Below(min) => Rule::TooSmall { min: value(&min) },
            Self::Above(max) => Rule::TooLarge { max: value(&max) },
        }
    }
}

fn range<T: PartialOrd>(v: T, min: Option<T>, max: Option<T>) -> Result<(), Bound<T>> {
    match (min, max) {
        (Some(min), _) if v < min => Err(Bound::Below(min)),
        (_, Some(max)) if v > max => Err(Bound::Above(max)),
        _ => Ok(()),
    }
}

/// Checks how many values a list holds against the field's `(min, max)`,
/// its most never more than `limit`: an empty list is no value, a count
/// out of bounds is refused with the type's own rule.
fn count_of(
    len: usize,
    (min, max, limit): (Option<u32>, Option<u32>, usize),
    too_few: impl FnOnce(u32) -> Rule,
    too_many: impl FnOnce(u32) -> Rule,
) -> Result<(), Rule> {
    let limit = u32::try_from(limit).unwrap_or(u32::MAX);
    let count = u32::try_from(len).unwrap_or(u32::MAX);
    let most = max.map_or(limit, |max| max.min(limit));
    match min {
        _ if count == 0 => Err(Rule::Empty),
        _ if count > most => Err(too_many(most)),
        Some(min) if count < min => Err(too_few(min)),
        _ => Ok(()),
    }
}

fn offered(
    options: &[Choice],
    id: Uuid,
    held: Option<&Value>,
    was_held: impl Fn(&Value) -> bool,
) -> Result<(), Rule> {
    match options.iter().find(|o| o.id == id) {
        None => Err(Rule::UnknownChoice { id }),
        Some(o) if o.archived && !held.is_some_and(was_held) => Err(Rule::ArchivedChoice { id }),
        Some(_) => Ok(()),
    }
}

fn of_kind(kind: &str, reference: &crate::Reference) -> Result<(), Rule> {
    if reference.kind() == kind {
        Ok(())
    } else {
        Err(Rule::ReferenceKind {
            expected: kind.to_owned(),
        })
    }
}

fn looks_like_email(text: &str) -> bool {
    let Some((user, host)) = text.split_once('@') else {
        return false;
    };
    !user.is_empty() && host.contains('.') && !text.contains(char::is_whitespace)
}

fn looks_like_phone(text: &str) -> bool {
    let digits = text.chars().filter(char::is_ascii_digit).count();
    (7..=15).contains(&digits)
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || " +-().".contains(c))
}

#[cfg(test)]
mod tests;
