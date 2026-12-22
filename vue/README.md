# magic_fields_vue

The custom fields of [magic_fields](https://github.com/rsansores/magic_fields),
for Vue 3, headless: what a form, a record's page and a listing need of a
field its users added — the types the crate serializes, the crate's checks
rule for rule, a field's and a record's state, what a cell says — and a
dispatcher that draws each type with the component **your** design system
registers for it. The logic of an editor of definitions comes with it, and
an unstyled signature pad. Nothing else is drawn.

**▶ [Try it live](https://rsansores.github.io/magic_fields/)** — a fleet's
trucks and the fields its company added to them, every input the demo's own
plain component, running entirely in your browser.

```sh
pnpm add magic_fields_vue
```

It needs Vue 3.5 or later, and is ESM only. Its version is the crate's: a
release of one is a release of both, and the package reads — and checks —
what that version of the crate does. `magic_fields_vue/core` is the part
with no framework: types, checks, formatting, the editor's logic.

## What the host serves

The package knows no URL. Your server reads the definitions and the values
with the crate, behind its own authorization, and answers with what the
crate serializes:

| The package needs   | The crate answers                                                              |
| ------------------- | ------------------------------------------------------------------------------ |
| the fields          | your definitions, each as a `Field` (`Definitions::fields`) → `Field[]`        |
| a record's values   | `Values::read` → values by field id, each a `FieldValue`                       |
| a page's values     | `Values::read_many` → the same, by record                                      |
| a write refused     | `Error::Refused` → `FieldRefusal[]`: `{"field", "rule", …}`                    |
| what it cannot know | the labels of your fields and options, the names of referenced rows (`Labels`) |

A form sends `changes` — `[fieldId, FieldValue | null][]` — which is what
`Values::write` takes.

## A record's fields in a form

```ts
import { useRecordFields } from 'magic_fields_vue'

const record = useRecordFields(fields, { held: () => truck.value?.values, defaults, labels })
record.state(field.id).refusalText.value // "At most 9.", before anything is sent
record.changes.value // what to send
```

By default a change of what the record holds starts the form again, and
every field is refused as a write of the whole record would be. A form that
sends only what changed, over a record its host reads again whenever it
likes, says so:

```ts
const record = useRecordFields(fields, {
  held: () => query.data.value?.values, // undefined while it is being read
  creating: () => isNew.value, // so a record still being read is not created
  defaults,
  keepTouched: true, // a refetch keeps what a person changed, and follows the rest
  refuse: 'moved', // only what moved, and a required field of a new record
})
record.refused.value[field.id] // why, by field
record.reveal() // a save was tried: show every refusal (`revealed`)
record.markPristine() // saved: what is entered is what the record holds
record.reseed() // someone saved first: show what won
```

`stored` is what the values are measured against — the record as last read,
or as last saved — and what each field's `held` is. Each field's
`refusal` is the record's verdict on it, so an input never shows a refusal
the record would not make.

`useField` is one field's state: its value, whether it is empty, why the
crate would refuse it (or, given `refusal`, why its record does), whether it changed, the options a person may choose
(an archived one only to the record that holds it) and what a cell says.

## Your components, by type

```ts
import { createApp } from 'vue'
import { registerFieldComponents } from 'magic_fields_vue'

const app = createApp(App)
const missing = registerFieldComponents(app, {
  text: { edit: TextField, read: Plain, cell: Plain },
  choice: { edit: ChoiceField, read: Plain, cell: Plain },
  // …
})
if (missing.length) console.warn('custom fields with no component', missing)
```

```vue
<DynamicField v-model="record.values[field.id]" :field="field" mode="edit" :labels="labels">
  <template #missing>…</template>
</DynamicField>
```

`DynamicField` has no markup of its own: it draws the component registered
for the field's type and mode (`edit`, `read`, `cell`), giving it
`FieldComponentProps` — the field, its `state`, its value and your labels —
and the `missing` slot, or nothing, for a type with none.

## The checks

`validate(field, value, held)` answers `null`, or the refusal the crate
answers for the same value — the same rule, in the same order, with the same
JSON. The crate is the judge: a form checks first so a person hears it before
the value is sent. `validators(fields, held)` gives a validator per key for
a form library, the held values by key too; the package depends on none.

A text field's pattern is checked as the crate's Rust `regex` reads it:
`\d`, `\w` and `\s` are Unicode there, and the package writes them in
Unicode properties before a browser compiles them. What JavaScript cannot
read so (`\b`, flags such as `(?i)`) is left to the crate.

The crate's tests write its verdict on a table of cases that breaks every
rule on both sides of every bound; the package's tests expect the same
verdicts (`src/core/contract/`).

## An editor of definitions

`settingsOf(type)` says what can be set for a type and what each setting
holds; `newField`, `changeType`, `withSetting`, `addOption`, `archiveOption`
and `moveOption` change a definition one step at a time;
`definitionProblems` says what it lacks or contradicts; `defaultField` is
the field its default is entered as, with the type's own component.
`useFieldEditor` does all of it over a ref.

## The signature pad

```vue
<SignaturePad v-model="signature" label="Received by" clear-label="Clear" />
```

A canvas and a button, unstyled: `mf-signature*` classes, `data-state`
(`empty`, `drawing`, `signed`) and `data-disabled` for your stylesheet. The
model is a PNG `data:` URL, `null` once cleared; the ink is black on white
whatever the theme. `useSignaturePad` is its logic, for a pad of your own.

## Words

The package's own words — why a value is refused, yes and no, a
definition's problems — are English (`englishMessages`); hand yours, whole
or in part, with `mergeMessages`. Numbers and dates are said with `Intl`, in
the locale and time zone you give — or in your own formats, through `say`
(`SayOptions`, `DynamicField`'s `say`), so a cell says them as the rest of
your screen does:

```ts
const { d, n, t } = useI18n()
const say: Say = {
  date: (date) => d(calendarDay(date), 'dayMonthYear'), // `YYYY-MM-DD`
  moment: (moment) => d(new Date(moment), 'dayMonthYearTime'), // RFC 3339
  number: (value, digits) =>
    n(value, { key: 'decimal', minimumFractionDigits: digits, maximumFractionDigits: digits }),
}
```

A decimal keeps every digit it is written with: past the 15 a JavaScript
number holds, its own digits are grouped and pointed with the signs `number`
says `-1234567.5` with. A refusal's bound (`At most 9.`) is said the same
way.

`fromText` reads what a person typed as a value of a type, as the crate's
`Value::from_text` reads it; `definitionProblems` finds what the crate's
`Field::problems` finds. The crate writes its readings and its problems on
tables of cases, and the package's tests expect them (`src/core/contract/`).

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rsansores/magic_fields/blob/main/LICENSE-APACHE) or
[MIT license](https://github.com/rsansores/magic_fields/blob/main/LICENSE-MIT) at your option.
