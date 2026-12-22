# magic_fields

[![crates.io](https://img.shields.io/crates/v/magic_fields.svg)](https://crates.io/crates/magic_fields)
[![docs.rs](https://docs.rs/magic_fields/badge.svg)](https://docs.rs/magic_fields)
[![CI](https://github.com/rsansores/magic_fields/actions/workflows/ci.yml/badge.svg)](https://github.com/rsansores/magic_fields/actions/workflows/ci.yml)

Typed custom fields over PostgreSQL: the fields the people who use your
application add to its records — a plate on a truck, a birthday on a
customer, the person who signed an inspection — each value kept in a column
of its own type. A number is a number, a date is a date, a person or a file
is a foreign key; so a value is checked against its field, indexed, filtered
and sorted like any other column, and never parsed back out of a text.

- **One value type** for the row, the API and the check: text, integer,
  decimal, yes or no, date, moment, email, phone, choice, multiple choice,
  reference and several references, as JSON
  `{"type": "decimal", "value": "12.50"}`, with an OpenAPI schema behind the
  `utoipa` feature.
- **Your definitions, your tables.** The crate owns no table and no
  migration: your fields, their labels, order and versions stay where they
  are, and the crate reads them through a trait.
- **One function from your migrations** creates the table of the values of
  one kind of record: a column per type, exactly one set per row, a foreign
  key per option and per kind of reference, a partial index per type — every
  key and index led by your tenant's column, if you have one.
- **Reads and writes with sqlx** on your connection, so your row security and
  triggers apply: one record's values, a page of records' in one statement,
  a write checked whole before anything is written, and the fragments a
  listing filters by a field with, through that field's index, and sorts by
  a field with, joining each record's value by the table's primary key.

## A field, from nothing

Add the crate:

```toml
[dependencies]
magic_fields = "0.1"
```

Install its function from a migration of yours — copy
[`sql/postgres/magic_fields.sql`](https://github.com/rsansores/magic_fields/blob/main/sql/postgres/magic_fields.sql)
into it, or call `magic_fields::install` — and create the table of the values
of your trucks beside the tables you already have:

```sql
-- Yours: the records, the definitions of their fields, the options of a
-- choice, and the rows a reference may name.
CREATE TABLE trucks  (id uuid PRIMARY KEY, name text NOT NULL);
CREATE TABLE fields  (id uuid PRIMARY KEY, label text NOT NULL);
CREATE TABLE options (id uuid PRIMARY KEY, field_id uuid NOT NULL REFERENCES fields, label text NOT NULL);
CREATE TABLE drivers (id uuid PRIMARY KEY, name text NOT NULL);

-- The crate's: the values of the trucks' fields.
SELECT magic_fields_create_values(
    'truck_values',              -- the table to create
    'trucks',                    -- the records that hold the values
    'fields', 'options',         -- your definitions and their options
    '{"driver": "drivers"}');    -- each kind of reference, and its table
```

A sixth argument names the leading columns — `ARRAY['tenant_id']` — that
every key and index of the table starts with, copied from the record on every
write; a seventh, the key column of your tables when it is not `id`. Every
table a key references — the records, the definitions, the options, each kind
of reference — has the leading columns too, and a unique key on them and its
key column (`UNIQUE (tenant_id, id)`). Scope the table of values by row
security on the leading columns: a listing's filter by a field then reads its
index by all its columns.

Then build a `Field` of each definition — the crate needs its id, its key,
whether it is required and the rules of its type — and read and write:

```rust,no_run
use async_trait::async_trait;
use magic_fields::{Definitions, Field, Rules, Value, Values};
use sqlx::PgConnection;
use uuid::Uuid;

/// Your definitions, read from your tables (here, built in memory).
struct Fleet(Vec<Field>);

#[async_trait]
impl Definitions for Fleet {
    async fn fields(&self, _: &mut PgConnection, ids: &[Uuid]) -> Result<Vec<Field>, sqlx::Error> {
        Ok(self.0.iter().filter(|f| ids.contains(&f.id())).cloned().collect())
    }
}

# async fn run(pool: sqlx::PgPool, truck: Uuid, plate: Uuid, axles: Uuid) -> Result<(), Box<dyn std::error::Error>> {
let fleet = Fleet(vec![
    Field::new(plate, "plate", Rules::text(10)).required(true),
    Field::new(axles, "axles", Rules::Integer { min: Some(2), max: Some(9) }),
]);
let values = Values::new("truck_values", "trucks").reference("driver");

let mut tx = pool.begin().await?;
values
    .write(&mut tx, &fleet, truck, &[
        (plate, Some(Value::Text("ABC-123".into()))),
        (axles, Some(Value::Integer(3))),
    ])
    .await?;
let record = values.read(&mut tx, &fleet.0, truck).await?;
assert_eq!(record[&axles], Value::Integer(3));
tx.commit().await?;
# Ok(())
# }
```

A value its field refuses is answered with the field's key and the rule it
breaks — `{"field": "axles", "rule": "too_large", "max": {"type": "integer",
"value": 9}}` — every refused value at once, and nothing written. A reference
to a row that is not there is refused the same way, by its foreign key.

A write checks the fields it names, and only those: `required` included. A
field it leaves out keeps what the record holds. When you create a record,
name every field you require, with `None` for one with no value, so that it
is refused.

`Values::holds` says whether a record holds a value for a field, and
`Values::count_choices` how many records hold each option of a choice — what
archiving one takes from. A listing filters its records by a field with
`Values::push_filter` and a `Comparison` — a text holds another in any case
with `Comparison::Contains` — sorts them with `Values::push_sort_join`, and
reads a record's text as an SQL expression, to search it its own way, with
`Values::push_text`.

[`examples/trucks.rs`](https://github.com/rsansores/magic_fields/blob/main/examples/trucks.rs)
does all of this against a database, and filters and sorts the trucks by
their fields:

```sh
DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres cargo run --example trucks
```

## What a type checks

| Type | Kept in | Its rules |
|---|---|---|
| `text` | `value_text` | length, a pattern (bounded, never backtracking) |
| `integer` | `value_num` | range; never beyond JavaScript's safe integers |
| `decimal` | `value_num` | range, digits after the point; exact, as a string in JSON |
| `boolean` | `value_bool` | |
| `date` | `value_date` | range |
| `datetime` | `value_ts` | range; to the microsecond |
| `email` | `value_text` | something, `@`, a host with a dot, no space |
| `phone` | `value_text` | 7 to 15 digits, and only spaces and `+-().` besides |
| `choice` | `value_option_id` | one of the field's options; an archived one only where it was held |
| `multi_choice` | a row per option | some of them, each once, as few and as many as the field says |
| `reference` | `value_<kind>_id` | a row of the field's kind, which its foreign key checks |
| `multi_reference` | a row per row referenced | rows of the field's kind, each once, as few and as many as the field says (at most `MAX_REFERENCES`) |

## In the browser: `magic_fields_vue`

[`magic_fields_vue`](https://github.com/rsansores/magic_fields/tree/main/vue)
is the crate's Vue 3 package, at the crate's version: the types of what it
serializes, the same checks rule for rule, a field's and a record's state
in a form, a dispatcher that draws each type with the component your design
system registers for it, the logic of an editor of definitions, and an
unstyled signature pad. It draws nothing else.
**▶ [The demo](https://rsansores.github.io/magic_fields/)**.

A `Field` is written as JSON for it — its id, key, whether it is required,
and its rules tagged by type — and, behind the `utoipa` feature, published
in your OpenAPI document as `Field`, its rules as `FieldRules`:

```json
{"id": "…", "key": "axles", "required": false, "type": "integer", "min": 2, "max": 9}
```

The two read and judge alike: `Value::from_text` reads what a person typed
as the package's `fromText` does, and `Field::problems` finds in a
definition what its `definitionProblems` finds — a key that is no name, a
least above a most, a choice with no option to offer — before you save it.
A server that refuses a definition with them publishes them as
`FieldDefinitionProblem`.

## What the crate leaves to you

Tenants, permissions, audit, file storage and labels are yours. The crate's
statements run on the connection you hand it, so your row-level security,
triggers and extra columns on the table of values apply to them as to your
own; its test suite runs against a host that adds all three.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.
