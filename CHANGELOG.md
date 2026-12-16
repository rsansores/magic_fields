# Changelog

## 0.1.1 — unreleased

The schema of a value, for a strict reader of an OpenAPI document. No JSON a value, a definition or a refusal reads or writes changes, nor any public item.

- With the `utoipa` feature, every alternative of `FieldValue` is a component of its own, named and described — `FieldValueText`, `FieldValueInteger`, `FieldValueDecimal`, `FieldValueBoolean`, `FieldValueDate`, `FieldValueDatetime`, `FieldValueEmail`, `FieldValuePhone`, `FieldValueChoice`, `FieldValueMultiChoice`, `FieldValueReference` — and `FieldValue` is a `oneOf` of references to them, whose `discriminator` on `type` maps each tag to its alternative. Each alternative's `type` and `value` are described; a reference's `value` is a reference to `FieldReference`. `FieldValue::schemas` registers the eleven with `FieldReference`, so an application that registers `FieldValue` has them all; one that copied the inline alternatives of 0.1.0 has nothing to change.

## 0.1.0 — 2026-12-15

The first version: typed custom fields over PostgreSQL.

- **`Value`**, one type for the row, the API and the check, tagged with its **`FieldType`** — `text`, `integer`, `decimal`, `boolean`, `date`, `datetime`, `email`, `phone`, `choice`, `multi_choice`, `reference` (a **`Reference`**: a kind and an id) — written as JSON `{"type", "value"}`: a decimal as a string, a date as `YYYY-MM-DD`, a moment as RFC 3339.
- **`Field`** (id, key, required) and **`Rules`**, a variant per type with its bounds, within what PostgreSQL holds (`MAX_TEXT`, `MAX_INTEGER`, `MIN_DATE`…`MAX_DATE`, `MIN_DATETIME`…`MAX_DATETIME`, no U+0000 in a text); **`Choice`** (an option, archived or not) and **`Pattern`** (a text's pattern, at most `MAX_PATTERN` characters and `PATTERN_SIZE_LIMIT` bytes compiled; **`PatternError`**). **`Field::validate(value, held)`** refuses a value with **`Refused`** — the field's key and the **`Rule`** it breaks.
- **`SQL`** and **`install`**: the function `magic_fields_create_values(table, owner, fields, options, references, leading, key)`, which creates the table of the values of one kind of record — a column per type, exactly one set per row, a foreign key per option and kind of reference, a partial index per type, led by the leading columns. The crate creates no table of its own.
- **`Definitions`**, the trait the application's definitions are read through, and **`Values`**: **`read`**, **`read_many`**, **`write`** (checked whole, written in a savepoint in two statements, a multiple choice an upserted row per option), **`push_filter`** with a **`Comparison`**, and **`push_sort_join`** (**`Unsupported`** for what a type does not take). **`Error`** says why a read or a write failed.
- **`Field`**, **`Rules`**, **`Choice`** and **`Pattern`** read and write JSON: a field as its id, key and `required` beside its rules tagged by `type`, each bound left out when unset and written as a value of the type is; a pattern as its text, compiled when read.
- **`magic_fields_vue`**, the Vue 3 package, headless, at the crate's version: the crate's types generated (`FieldValue`, `Field`, `FieldRules`, `FieldRefusal`…), **`validate`** / **`validateRecord`** / **`validators`** refusing as the crate does, rule for rule; **`cellText`**, **`refusalText`**, **`fromText`**, **`changes`**; the composables **`useField`**, **`useRecordFields`**, **`useFieldEditor`**; **`DynamicField`**, the dispatcher, with **`registerFieldComponents`**; the logic of an editor of definitions (**`settingsOf`**, **`definitionProblems`**…); and an unstyled **`SignaturePad`** (**`useSignaturePad`**). Its demo is published as the repository's page.
- With the `utoipa` feature, the schemas `FieldValue`, `FieldReference`, `FieldType`, `FieldRefusal` and `FieldRule`, every text, number and list bounded.
