//! What a listing of an application's records pushes to filter and sort
//! them by a field.

use rust_decimal::Decimal;
use sqlx::{Postgres, QueryBuilder};

use crate::values::ident;
use crate::{Field, FieldType, Rules, Value, Values};

/// How a listing compares a field's value with one it is given.
///
/// What each type takes: every type is [`Set`](Self::Set) or
/// [`Unset`](Self::Unset) and [`Equals`](Self::Equals) a value of its type
/// (a multiple choice `Equals` a [`Value::Choice`] when it holds that
/// option, several references a [`Value::Reference`] when they hold that
/// row); the texts, numbers, dates and moments are ordered too, and take
/// the rest but [`Contains`](Self::Contains), which only a text, an email
/// and a phone take.
///
/// ```
/// use magic_fields::{Comparison, Value};
///
/// let adults = Comparison::AtLeast(Value::Integer(18));
/// # let _ = adults;
/// ```
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Comparison {
    /// The record holds this value (a multiple choice: this option; several
    /// references: this row).
    Equals(Value),
    /// The record's value is less than this one.
    Less(Value),
    /// The record's value is this one or less.
    AtMost(Value),
    /// The record's value is greater than this one.
    Greater(Value),
    /// The record's value is this one or greater.
    AtLeast(Value),
    /// The record's value is between these two, both included.
    Between(Value, Value),
    /// The record holds a value for the field.
    Set,
    /// The record holds no value for the field.
    Unset,
    /// The record's text holds this one, in any case — `Contains("abc")`
    /// finds `xABCx` — as the database's collation folds it (`ILIKE`). A
    /// `%`, a `_` or a `\` in it is that character, no wildcard.
    ///
    /// It reads every value of the field rather than the index of its type,
    /// which orders the texts but cannot find one inside another.
    Contains(String),
}

/// A comparison or a sort a field's type does not take, or a value the
/// database cannot hold.
///
/// ```
/// use magic_fields::{Comparison, Field, Rules, Value, Values};
/// use sqlx::{Postgres, QueryBuilder};
/// use uuid::Uuid;
///
/// let values = Values::new("equipment_values", "equipment");
/// let active = Field::new(Uuid::nil(), "active", Rules::Boolean);
/// let mut query = QueryBuilder::<Postgres>::new("");
/// let refused = values
///     .push_filter(&mut query, "e.id", &active, &Comparison::Greater(Value::Boolean(false)))
///     .unwrap_err();
/// assert_eq!(refused.field(), "active");
/// assert_eq!(refused.to_string(), "`active` (boolean) cannot be compared so");
/// ```
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("`{field}` ({field_type}) cannot be {what}")]
pub struct Unsupported {
    field: String,
    field_type: FieldType,
    what: &'static str,
}

impl Unsupported {
    fn of(field: &Field, what: &'static str) -> Self {
        Self {
            field: field.key().to_owned(),
            field_type: field.field_type(),
            what,
        }
    }

    /// The key of the field.
    pub fn field(&self) -> &str {
        &self.field
    }
}

enum Bind {
    Text(String),
    Num(Decimal),
    Date(time::Date),
    Ts(time::OffsetDateTime),
    Bool(bool),
    Id(uuid::Uuid),
}

impl Values {
    /// Pushes a condition on the record whose key is the SQL expression
    /// `owner` (`e.id`) to hold a value of `field` that compares so —
    /// `e.id IN (SELECT owner_id FROM values WHERE field_id = … AND value_num > …)`,
    /// its values bound — for the application to place in its `WHERE`.
    ///
    /// The subquery reads the partial index of the field's type, which the
    /// table's leading columns lead. It names no leading column: an
    /// application with leading columns scopes the table of values by its
    /// row security, which adds their condition to the subquery, for the
    /// index to be read by all its columns. Scoped only by the listing's
    /// own `WHERE`, the subquery reads the index with its leading columns
    /// unconstrained.
    ///
    /// A value the database cannot hold (a text with U+0000, a date
    /// outside [`MIN_DATE`](crate::MIN_DATE)..=[`MAX_DATE`](crate::MAX_DATE))
    /// is [`Unsupported`], as a value of another type is.
    ///
    /// ```
    /// use magic_fields::{Comparison, Field, Rules, Value, Values};
    /// use sqlx::{Postgres, QueryBuilder};
    /// use uuid::Uuid;
    ///
    /// let values = Values::new("equipment_values", "equipment");
    /// let hours = Field::new(Uuid::nil(), "hours", Rules::integer());
    ///
    /// let mut query = QueryBuilder::<Postgres>::new("SELECT e.id FROM equipment e WHERE ");
    /// values.push_filter(&mut query, "e.id", &hours, &Comparison::Greater(Value::Integer(100))).unwrap();
    /// assert_eq!(
    ///     query.sql(),
    ///     "SELECT e.id FROM equipment e WHERE e.id IN (SELECT v.owner_id FROM \"equipment_values\" v \
    ///      WHERE v.field_id = $1 AND v.value_num > $2)",
    /// );
    /// ```
    pub fn push_filter(
        &self,
        query: &mut QueryBuilder<'_, Postgres>,
        owner: &str,
        field: &Field,
        comparison: &Comparison,
    ) -> Result<(), Unsupported> {
        let column = self
            .column_of(field)
            .ok_or_else(|| Unsupported::of(field, "compared"))?;
        if let Comparison::Contains(part) = comparison {
            return self.push_contains(query, owner, field, part);
        }
        let ordered = ordered(field.field_type());
        let (op, values): (&str, Vec<&Value>) = match comparison {
            Comparison::Set => ("", vec![]),
            Comparison::Unset => {
                query.push(format!(
                    "NOT EXISTS (SELECT 1 FROM {} v WHERE v.owner_id = {owner} AND v.field_id = ",
                    self.quoted()
                ));
                query.push_bind(field.id()).push(")");
                return Ok(());
            }
            Comparison::Equals(v) => ("=", vec![v]),
            Comparison::Less(v) if ordered => ("<", vec![v]),
            Comparison::AtMost(v) if ordered => ("<=", vec![v]),
            Comparison::Greater(v) if ordered => (">", vec![v]),
            Comparison::AtLeast(v) if ordered => (">=", vec![v]),
            Comparison::Between(a, b) if ordered => ("BETWEEN", vec![a, b]),
            _ => return Err(Unsupported::of(field, "compared so")),
        };
        let binds: Vec<Bind> = values
            .iter()
            .copied()
            .map(|v| bind_of(field, v))
            .collect::<Option<_>>()
            .ok_or_else(|| Unsupported::of(field, "compared with a value of another type"))?;
        if values.iter().any(|v| !storable(v)) {
            return Err(Unsupported::of(
                field,
                "compared with a value the database cannot hold",
            ));
        }

        query.push(format!(
            "{owner} IN (SELECT v.owner_id FROM {} v WHERE v.field_id = ",
            self.quoted()
        ));
        query.push_bind(field.id());
        if !binds.is_empty() {
            query.push(format!(" AND v.{column} {op} "));
        }
        for (i, bind) in binds.into_iter().enumerate() {
            if i > 0 {
                query.push(" AND ");
            }
            match bind {
                Bind::Text(t) => query.push_bind(t),
                Bind::Num(n) => query.push_bind(n),
                Bind::Date(d) => query.push_bind(d),
                Bind::Ts(t) => query.push_bind(t),
                Bind::Bool(b) => query.push_bind(b),
                Bind::Id(id) => query.push_bind(id),
            };
        }
        query.push(")");
        Ok(())
    }

    /// Pushes a `LEFT JOIN` of the value of `field` of the record whose key
    /// is `owner`, as `alias`, and answers the SQL expression to `ORDER BY`
    /// (`alias.value_num`); a record with no value sorts as `NULL`.
    ///
    /// Only an ordered type sorts: a text, an email, a phone, a number, a
    /// date, a moment or a yes or no. A choice sorts by its options' order,
    /// which is the application's: it joins its options itself.
    ///
    /// The join finds each record's value by the table's primary key
    /// (`owner_id`, `field_id`, `ordinal`), or hashes the field's values
    /// when the listing reads most of its records: the partial index of the
    /// field's type cannot drive it, since a record with no value has no
    /// row there to be found. What keeps a sorted page cheap is a filter
    /// that narrows the records ([`push_filter`](Self::push_filter), which
    /// does read the type's index) or the listing's own conditions.
    ///
    /// # Panics
    ///
    /// An `alias` that is not a lower-case identifier panics: it is the
    /// application's code, never its input.
    ///
    /// ```
    /// use magic_fields::{Field, Rules, Values};
    /// use sqlx::{Postgres, QueryBuilder};
    /// use uuid::Uuid;
    ///
    /// let values = Values::new("equipment_values", "equipment");
    /// let hours = Field::new(Uuid::nil(), "hours", Rules::integer());
    ///
    /// let mut query = QueryBuilder::<Postgres>::new("SELECT e.id FROM equipment e ");
    /// let by = values.push_sort_join(&mut query, "e.id", &hours, "hours").unwrap();
    /// query.push(format!(" ORDER BY {by} DESC NULLS LAST"));
    /// assert!(query.sql().ends_with(r#"ORDER BY "hours".value_num DESC NULLS LAST"#));
    /// ```
    pub fn push_sort_join(
        &self,
        query: &mut QueryBuilder<'_, Postgres>,
        owner: &str,
        field: &Field,
        alias: &str,
    ) -> Result<String, Unsupported> {
        let alias = ident("alias", alias);
        let sorts = ordered(field.field_type()) || field.field_type() == FieldType::Boolean;
        let column = self
            .column_of(field)
            .filter(|_| sorts)
            .ok_or_else(|| Unsupported::of(field, "sorted by"))?;
        query.push(format!(
            "LEFT JOIN {} {alias} ON {alias}.owner_id = {owner} AND {alias}.ordinal = 0 AND {alias}.field_id = ",
            self.quoted()
        ));
        query.push_bind(field.id());
        Ok(format!("{alias}.{column}"))
    }

    /// Pushes the SQL expression of the text the record whose key is the SQL
    /// expression `owner` (`e.id`) holds for `field` — a text, an email or a
    /// phone — or `NULL` when it holds none: a scalar subquery, its field
    /// bound, for a listing to search, show or compare the text its own way
    /// (folding accents, say, as [`Comparison::Contains`] does not).
    ///
    /// ```
    /// use magic_fields::{Field, Rules, Values};
    /// use sqlx::{Postgres, QueryBuilder};
    /// use uuid::Uuid;
    ///
    /// let values = Values::new("equipment_values", "equipment");
    /// let plate = Field::new(Uuid::nil(), "plate", Rules::text(10));
    ///
    /// let mut query = QueryBuilder::<Postgres>::new("SELECT e.id FROM equipment e WHERE lower(");
    /// values.push_text(&mut query, "e.id", &plate).unwrap();
    /// query.push(") LIKE 'abc%'");
    /// assert_eq!(
    ///     query.sql(),
    ///     "SELECT e.id FROM equipment e WHERE lower((SELECT v.value_text FROM \"equipment_values\" v \
    ///      WHERE v.owner_id = e.id AND v.ordinal = 0 AND v.field_id = $1)) LIKE 'abc%'",
    /// );
    /// ```
    pub fn push_text(
        &self,
        query: &mut QueryBuilder<'_, Postgres>,
        owner: &str,
        field: &Field,
    ) -> Result<(), Unsupported> {
        if !texts(field.field_type()) {
            return Err(Unsupported::of(field, "read as a text"));
        }
        query.push(format!(
            "(SELECT v.value_text FROM {} v WHERE v.owner_id = {owner} AND v.ordinal = 0 AND v.field_id = ",
            self.quoted()
        ));
        query.push_bind(field.id()).push(")");
        Ok(())
    }

    fn push_contains(
        &self,
        query: &mut QueryBuilder<'_, Postgres>,
        owner: &str,
        field: &Field,
        part: &str,
    ) -> Result<(), Unsupported> {
        if !texts(field.field_type()) {
            return Err(Unsupported::of(field, "compared so"));
        }
        if part.contains('\0') {
            return Err(Unsupported::of(
                field,
                "compared with a value the database cannot hold",
            ));
        }
        let mut pattern = String::with_capacity(part.len() + 2);
        pattern.push('%');
        for c in part.chars() {
            if matches!(c, '%' | '_' | '\\') {
                pattern.push('\\');
            }
            pattern.push(c);
        }
        pattern.push('%');
        query.push(format!(
            "{owner} IN (SELECT v.owner_id FROM {} v WHERE v.field_id = ",
            self.quoted()
        ));
        query
            .push_bind(field.id())
            .push(" AND v.value_text ILIKE ")
            .push_bind(pattern)
            .push(" ESCAPE '\\')");
        Ok(())
    }

    fn column_of(&self, field: &Field) -> Option<String> {
        Some(
            match field.rules() {
                Rules::Text { .. } | Rules::Email | Rules::Phone => "value_text",
                Rules::Integer { .. } | Rules::Decimal { .. } => "value_num",
                Rules::Date { .. } => "value_date",
                Rules::DateTime { .. } => "value_ts",
                Rules::Boolean => "value_bool",
                Rules::Choice { .. } | Rules::MultiChoice { .. } => "value_option_id",
                Rules::Reference { kind } | Rules::MultiReference { kind, .. } => {
                    return self.reference_column(field, kind).ok()
                }
            }
            .to_owned(),
        )
    }
}

fn ordered(t: FieldType) -> bool {
    matches!(
        t,
        FieldType::Text
            | FieldType::Email
            | FieldType::Phone
            | FieldType::Integer
            | FieldType::Decimal
            | FieldType::Date
            | FieldType::DateTime
    )
}

/// Whether a type is kept as a text: a text, an email, a phone.
fn texts(t: FieldType) -> bool {
    matches!(t, FieldType::Text | FieldType::Email | FieldType::Phone)
}

fn bind_of(field: &Field, value: &Value) -> Option<Bind> {
    Some(match (field.field_type(), value) {
        (FieldType::Text, Value::Text(t))
        | (FieldType::Email, Value::Email(t))
        | (FieldType::Phone, Value::Phone(t)) => Bind::Text(t.clone()),
        (FieldType::Integer, Value::Integer(n)) => Bind::Num(Decimal::from(*n)),
        (FieldType::Decimal, Value::Decimal(n)) => Bind::Num(*n),
        (FieldType::Date, Value::Date(d)) => Bind::Date(*d),
        (FieldType::DateTime, Value::DateTime(t)) => Bind::Ts(*t),
        (FieldType::Boolean, Value::Boolean(b)) => Bind::Bool(*b),
        (FieldType::Choice | FieldType::MultiChoice, Value::Choice(id)) => Bind::Id(*id),
        (FieldType::Reference | FieldType::MultiReference, Value::Reference(r)) => {
            match field.rules() {
                Rules::Reference { kind } | Rules::MultiReference { kind, .. }
                    if kind == r.kind() =>
                {
                    Bind::Id(r.id())
                }
                _ => return None,
            }
        }
        _ => return None,
    })
}

/// Whether PostgreSQL can hold the value: no U+0000 in a text, no date or
/// moment outside the crate's range.
fn storable(value: &Value) -> bool {
    match value {
        Value::Text(t) | Value::Email(t) | Value::Phone(t) => !t.contains('\0'),
        Value::Date(d) => (crate::MIN_DATE..=crate::MAX_DATE).contains(d),
        Value::DateTime(t) => (crate::MIN_DATETIME..=crate::MAX_DATETIME).contains(t),
        _ => true,
    }
}
