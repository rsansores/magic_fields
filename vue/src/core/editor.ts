// The logic of an editor of definitions: per type, what can be set and how
// a default is entered; a field changed one setting at a time; what a
// definition lacks or contradicts before the host saves it. No markup: the
// host draws each setting with its design system.

import type { Field, FieldChoice, FieldType, FieldValue } from './contract/types.js'
import { compareDecimal, isDecimal } from './decimal.js'
import {
  MAX_CHOICES,
  MAX_KEY,
  MAX_KIND,
  MAX_OPTIONS,
  MAX_PATTERN,
  MAX_REFERENCES,
  MAX_TEXT,
} from './limits.js'
import { dateKey, readMoment } from './moments.js'
import { compilePattern } from './pattern.js'
import { validate } from './validate.js'

/** Every type, in the order an editor offers them. */
export const FIELD_TYPES: readonly FieldType[] = [
  'text',
  'integer',
  'decimal',
  'boolean',
  'date',
  'datetime',
  'email',
  'phone',
  'choice',
  'multi_choice',
  'reference',
  'multi_reference',
]

/**
 * What a setting holds, so an editor knows how to draw its input: a count
 * (a whole number from 0), a value of the field's own type (a bound), a
 * pattern, the field's options, or a kind of reference.
 */
export type SettingKind = 'count' | 'bound' | 'pattern' | 'options' | 'kind'

/** A setting of a type: its name — the key it has in the definition's JSON — and what it holds. */
export interface Setting {
  name: 'min_length' | 'max_length' | 'pattern' | 'min' | 'max' | 'scale' | 'options' | 'kind'
  kind: SettingKind
  /** The most a count may be, when the crate bounds it. */
  most?: number
}

/** The settings of each type, in the order an editor shows them. */
export function settingsOf(type: FieldType): Setting[] {
  switch (type) {
    case 'text':
      return [
        { name: 'min_length', kind: 'count', most: MAX_TEXT },
        { name: 'max_length', kind: 'count', most: MAX_TEXT },
        { name: 'pattern', kind: 'pattern' },
      ]
    case 'integer':
    case 'date':
    case 'datetime':
      return [
        { name: 'min', kind: 'bound' },
        { name: 'max', kind: 'bound' },
      ]
    case 'decimal':
      return [
        { name: 'min', kind: 'bound' },
        { name: 'max', kind: 'bound' },
        { name: 'scale', kind: 'count', most: 28 },
      ]
    case 'choice':
      return [{ name: 'options', kind: 'options' }]
    case 'multi_choice':
      return [
        { name: 'options', kind: 'options' },
        { name: 'min', kind: 'count', most: MAX_CHOICES },
        { name: 'max', kind: 'count', most: MAX_CHOICES },
      ]
    case 'reference':
      return [{ name: 'kind', kind: 'kind' }]
    case 'multi_reference':
      return [
        { name: 'kind', kind: 'kind' },
        { name: 'min', kind: 'count', most: MAX_REFERENCES },
        { name: 'max', kind: 'count', most: MAX_REFERENCES },
      ]
    case 'boolean':
    case 'email':
    case 'phone':
      return []
  }
}

/** A field of `type` with no setting set but those it cannot be without (no options, the kind `kind`). */
export function newField(id: string, key: string, type: FieldType, kind = ''): Field {
  switch (type) {
    case 'choice':
    case 'multi_choice':
      return { id, key, required: false, type, options: [] }
    case 'reference':
    case 'multi_reference':
      return { id, key, required: false, type, kind }
    default:
      return { id, key, required: false, type } as Field
  }
}

/** `field` as a field of `type`: its id, key and whether it is required kept, its options kept between choices, every other setting dropped. */
export function changeType(field: Field, type: FieldType): Field {
  if (field.type === type) return field
  const next = newField(field.id, field.key, type, 'kind' in field ? field.kind : '')
  next.required = field.required ?? false
  const options = 'options' in field ? field.options : null
  return options && (next.type === 'choice' || next.type === 'multi_choice') ? { ...next, options } : next
}

/** `field` with the setting `name` set to `value`, or left out when `value` is `undefined` or `null`. */
export function withSetting(field: Field, name: Setting['name'], value: unknown): Field {
  const next = { ...field } as Record<string, unknown>
  if (value == null) delete next[name]
  else next[name] = value
  return next as Field
}

/** `field` with `required` set. */
export const withRequired = (field: Field, required: boolean): Field => ({ ...field, required })

/** `field` with the option `id` added last, offered. */
export function addOption(field: Field, id: string): Field {
  if (field.type !== 'choice' && field.type !== 'multi_choice') return field
  return { ...field, options: [...field.options, { id, archived: false }] }
}

/** `field` with the option `id` archived — kept in the values that chose it, offered to no new one — or offered again. */
export function archiveOption(field: Field, id: string, archived = true): Field {
  if (field.type !== 'choice' && field.type !== 'multi_choice') return field
  return { ...field, options: field.options.map((o): FieldChoice => (o.id === id ? { ...o, archived } : o)) }
}

/** `field` with the option `id` moved to `index`. The order of options is the host's to keep; the crate holds none. */
export function moveOption(field: Field, id: string, index: number): Field {
  if (field.type !== 'choice' && field.type !== 'multi_choice') return field
  const options = field.options.filter((o) => o.id !== id)
  const moved = field.options.find((o) => o.id === id)
  if (!moved) return field
  options.splice(Math.max(0, Math.min(index, options.length)), 0, moved)
  return { ...field, options }
}

/**
 * The field a default of `field` is entered as: the same rules, never
 * required — a default is a value of the field's own type, drawn with the
 * type's own input, and checked as a value of the field is
 * (`validateDefault`).
 */
export function defaultField(field: Field): Field {
  return { ...field, required: false }
}

/** A default of `field` checked as a new value would be: an archived option is no default. */
export const validateDefault = (field: Field, value: FieldValue | null) =>
  validate(defaultField(field), value)

/** What a definition lacks or contradicts, named for the setting it is about. */
export type DefinitionProblem = { setting: Setting['name'] | 'key'; problem: ProblemName; max?: number }

/** The names of a definition's problems. */
export type ProblemName =
  | 'no_key'
  | 'bad_key'
  | 'min_above_max'
  | 'too_long'
  | 'bad_bound'
  | 'bad_pattern'
  | 'no_options'
  | 'repeated_option'
  | 'no_kind'
  | 'bad_kind'

const NAME = /^[a-z][a-z0-9_]*$/

/**
 * What `field` lacks or contradicts, before the host saves it: a key, its
 * bounds in order and of its type, a pattern that reads, options, a kind.
 * The crate takes any of these and checks values against them as they are;
 * these are what a person would not mean.
 */
export function definitionProblems(field: Field): DefinitionProblem[] {
  const found: DefinitionProblem[] = []
  const add = (setting: DefinitionProblem['setting'], problem: ProblemName, max?: number) =>
    found.push(max == null ? { setting, problem } : { setting, problem, max })
  if (field.key === '') add('key', 'no_key')
  else if (!NAME.test(field.key)) add('key', 'bad_key')
  else if (field.key.length > MAX_KEY) add('key', 'too_long', MAX_KEY)
  switch (field.type) {
    case 'text':
      for (const name of ['min_length', 'max_length'] as const)
        if ((field[name] ?? 0) > MAX_TEXT) add(name, 'too_long', MAX_TEXT)
      if (field.min_length != null && field.max_length != null && field.min_length > field.max_length)
        add('min_length', 'min_above_max')
      if (
        field.pattern != null &&
        (compilePattern(field.pattern) == null ||
          [...field.pattern].length > MAX_PATTERN ||
          // PostgreSQL keeps it in no text.
          field.pattern.includes('\0'))
      )
        add('pattern', 'bad_pattern')
      break
    case 'integer':
      if (field.min != null && field.max != null && field.min > field.max) add('min', 'min_above_max')
      break
    case 'decimal': {
      const bad = (['min', 'max'] as const).filter((n) => field[n] != null && !isDecimal(field[n]!))
      for (const n of bad) add(n, 'bad_bound')
      if (!bad.length && field.min != null && field.max != null && compareDecimal(field.min, field.max) > 0)
        add('min', 'min_above_max')
      break
    }
    case 'date':
    case 'datetime': {
      const key = field.type === 'date' ? dateKey : (t: string) => readMoment(t)?.micros ?? null
      const bad = (['min', 'max'] as const).filter((n) => field[n] != null && key(field[n]!) == null)
      for (const n of bad) add(n, 'bad_bound')
      if (!bad.length && field.min != null && field.max != null && key(field.min)! > key(field.max)!)
        add('min', 'min_above_max')
      break
    }
    case 'choice':
    case 'multi_choice': {
      if (field.options.length > MAX_OPTIONS) add('options', 'too_long', MAX_OPTIONS)
      else {
        if (!field.options.some((o) => !o.archived)) add('options', 'no_options')
        if (new Set(field.options.map((o) => o.id)).size !== field.options.length)
          add('options', 'repeated_option')
      }
      if (field.type === 'multi_choice') countBounds(field, MAX_CHOICES, add)
      break
    }
    case 'reference':
    case 'multi_reference':
      if (field.kind === '') add('kind', 'no_kind')
      else if (!NAME.test(field.kind) || field.kind.length > MAX_KIND) add('kind', 'bad_kind')
      if (field.type === 'multi_reference') countBounds(field, MAX_REFERENCES, add)
      break
  }
  return found
}

/** A list's `min` and `max`: each no more than `limit`, in order. */
function countBounds(
  field: { min?: number | null; max?: number | null },
  limit: number,
  add: (setting: 'min' | 'max', problem: ProblemName, max?: number) => void,
): void {
  for (const name of ['min', 'max'] as const) if ((field[name] ?? 0) > limit) add(name, 'too_long', limit)
  if (field.min != null && field.max != null && field.min > field.max) add('min', 'min_above_max')
}
