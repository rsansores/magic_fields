# Changelog

## Unreleased

The first version: typed custom fields over PostgreSQL.

- **`Value`**, one type for the row, the API and the check, tagged with its **`FieldType`** — `text`, `integer`, `decimal`, `boolean`, `date`, `datetime`, `email`, `phone`, `choice`, `multi_choice`, `reference` (a **`Reference`**: a kind and an id) — written as JSON `{"type", "value"}`: a decimal as a string, a date as `YYYY-MM-DD`, a moment as RFC 3339.
- **`Field`** (id, key, required) and **`Rules`**, a variant per type with its bounds, within what PostgreSQL holds (`MAX_TEXT`, `MAX_INTEGER`, `MIN_DATE`…`MAX_DATE`, `MIN_DATETIME`…`MAX_DATETIME`, no U+0000 in a text); **`Choice`** (an option, archived or not) and **`Pattern`** (a text's pattern, at most `MAX_PATTERN` characters and `PATTERN_SIZE_LIMIT` bytes compiled; **`PatternError`**). **`Field::validate(value, held)`** refuses a value with **`Refused`** — the field's key and the **`Rule`** it breaks.
- **`SQL`** and **`install`**: the function `magic_fields_create_values(table, owner, fields, options, references, leading, key)`, which creates the table of the values of one kind of record — a column per type, exactly one set per row, a foreign key per option and kind of reference, a partial index per type, led by the leading columns. The crate creates no table of its own.
- **`Definitions`**, the trait the application's definitions are read through, and **`Values`**: **`read`**, **`read_many`**, **`write`** (checked whole, written in a savepoint in two statements, a multiple choice an upserted row per option), **`push_filter`** with a **`Comparison`**, and **`push_sort_join`** (**`Unsupported`** for what a type does not take). **`Error`** says why a read or a write failed.
- With the `utoipa` feature, the schemas `FieldValue`, `FieldReference`, `FieldType`, `FieldRefusal` and `FieldRule`, every text, number and list bounded.
