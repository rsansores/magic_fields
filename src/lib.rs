//! Typed custom fields over PostgreSQL: the fields the people who use your
//! application add to its records — a plate on a truck, a birthday on a
//! customer, the person who signed an inspection — each value kept in a
//! column of its own type, so it is checked, indexed, filtered and sorted
//! like any other column.
//!
//! - A [`Value`] is one type for the row it is read from, the JSON an API
//!   carries and the check against its field: text, integer, decimal, yes or
//!   no, date, moment, email, phone, choice, multiple choice, reference and
//!   several references ([`FieldType`]).
//! - A [`Field`] is what the crate needs of the application's definition —
//!   its id, key, whether it is required, and the [`Rules`] of its type —
//!   and checks a value ([`Field::validate`]), refusing it by the rule it
//!   breaks, with the field's key ([`Refused`], [`Rule`]).
//! - The definitions are the application's, in its tables, read through
//!   [`Definitions`]. The crate owns no table and no migration: the
//!   application runs [`SQL`] from a migration of its own and calls
//!   `magic_fields_create_values` there, which creates the table of the
//!   values of one kind of record — a column per type, exactly one set per
//!   row, a foreign key per option and per kind of reference, a partial
//!   index per type, every key and index led by the application's leading
//!   columns (a tenant's).
//! - [`Values`] reads and writes that table on a `&mut PgConnection`: one
//!   record's values, a page of records' in one statement, and a write
//!   checked whole before anything is written; and pushes the fragments a
//!   listing filters its records by ([`Values::push_filter`],
//!   [`Comparison`]), through the index of the field's type, and sorts them
//!   by ([`Values::push_sort_join`]).
//!
//! Nothing in the crate knows tenants, permissions, audit or file storage:
//! the application's row security, triggers and columns on the table of
//! values apply to the crate's statements as to its own.
//!
//! ```no_run
//! use magic_fields::{Definitions, Value, Values};
//! use uuid::Uuid;
//!
//! # async fn run(pool: sqlx::PgPool, definitions: &dyn Definitions, truck: Uuid, plate: Uuid) -> Result<(), Box<dyn std::error::Error>> {
//! let values = Values::new("truck_values", "trucks").reference("user");
//!
//! let mut tx = pool.begin().await?;
//! values
//!     .write(&mut tx, definitions, truck, &[(plate, Some(Value::Text("ABC-123".into())))])
//!     .await?;
//! let fields = definitions.fields(&mut tx, &[plate]).await?;
//! let record = values.read(&mut tx, &fields, truck).await?;
//! assert_eq!(record[&plate], Value::Text("ABC-123".into()));
//! tx.commit().await?;
//! # Ok(())
//! # }
//! ```
//!
//! # Features
//!
//! - `utoipa`: `utoipa::ToSchema` for [`Value`] (`FieldValue`), [`Reference`]
//!   (`FieldReference`), [`FieldType`], [`Refused`] (`FieldRefusal`) and
//!   [`Rule`] (`FieldRule`): the schemas of an application's OpenAPI
//!   document, every text, number and list bounded as the crate checks it.
//!   `FieldValue` is a `oneOf` of a described component per type
//!   (`FieldValueText`, `FieldValueMultiChoice`…), told apart by the mapping
//!   of a discriminator on `type`.
//!
//! # Public dependencies
//!
//! - [`sqlx`] 0.8: the connection every read and write runs on, the query
//!   builder a listing's fragments are pushed to, and the database error
//!   ([`Error::Database`]).
//! - [`uuid`] 1: the keys of records, fields, options and referenced rows.
//! - [`rust_decimal`] 1: a decimal value.
//! - [`time`] 0.3: a date and a moment.
//! - [`async_trait`] 0.1: [`Definitions`] is `#[async_trait]`, so it is
//!   held as `dyn`; an application implements it with it too.
//! - [`utoipa`](https://docs.rs/utoipa) 5, with `utoipa`: the schemas.

#![deny(missing_docs)]

#[cfg(test)]
mod contract_tests;
mod error;
mod field;
#[cfg(feature = "utoipa")]
mod openapi;
mod query;
mod sql;
mod value;
mod values;

pub use error::{Error, Refused, Rule};
pub use field::{
    Choice, DefinitionProblem, Field, Pattern, PatternError, ProblemName, Rules, SettingName,
    MAX_KEY, MAX_OPTIONS, MAX_PATTERN, PATTERN_SIZE_LIMIT,
};
pub use query::{Comparison, Unsupported};
pub use sql::{install, SQL};
pub use value::{
    FieldType, Reference, Unreadable, Value, MAX_CHOICES, MAX_DATE, MAX_DATETIME, MAX_EMAIL,
    MAX_INTEGER, MAX_KIND, MAX_PHONE, MAX_REFERENCES, MAX_TEXT, MIN_DATE, MIN_DATETIME,
};
pub use values::{Definitions, Record, Values};

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
