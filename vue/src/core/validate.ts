// A value checked against its field, as the crate checks it: the same
// rules, in the same order, refused with the same JSON
// (`Field::validate`). The crate is the judge — a form checks first so a
// person hears it before the value is sent, and the server says it again.

import type { Field, FieldChoice, FieldRefusal, FieldRule, FieldType, FieldValue } from './contract/types.js'
import { compareDecimal, isDecimal, scaleOf } from './decimal.js'
import {
  MAX_CHOICES,
  MAX_DATE,
  MAX_DATETIME,
  MAX_EMAIL,
  MAX_INTEGER,
  MAX_PHONE,
  MAX_REFERENCES,
  MAX_TEXT,
  MIN_DATE,
  MIN_DATETIME,
} from './limits.js'
import { dateKey, readMoment } from './moments.js'
import { compilePattern } from './pattern.js'

/** The type of field a value is of. */
export const typeOf = (value: FieldValue): FieldType => value.type

/**
 * Checks `value`, the value a record is to hold for `field` (`null`: none),
 * as the crate does: `null` when the crate takes it, or the refusal it
 * answers. `held` is the value the record holds now: an archived option is
 * kept in a value that held it, and refused for a new one.
 *
 * A pattern is checked as the crate's Rust `regex` reads it; what
 * JavaScript cannot read so is left to the crate. A value the crate would not read at all — a decimal,
 * a date or a moment not written as it writes them, an integer with a
 * fraction — is refused as `wrong_type`: it is no value of the type.
 */
export function validate(
  field: Field,
  value: FieldValue | null | undefined,
  held?: FieldValue | null,
): FieldRefusal | null {
  if (value == null) return field.required ? { field: field.key, rule: 'required' } : null
  const rule = check(field, value, held ?? null)
  return rule ? ({ field: field.key, ...rule } as FieldRefusal) : null
}

/**
 * Checks the values a record is to hold, field by field: what `validate`
 * refuses, in the order of `fields`. A field `values` leaves out is checked
 * as one with no value.
 */
export function validateRecord(
  fields: readonly Field[],
  values: Readonly<Record<string, FieldValue | null | undefined>>,
  held: Readonly<Record<string, FieldValue | null | undefined>> = {},
): FieldRefusal[] {
  return fields.flatMap((f) => validate(f, values[f.id], held[f.id]) ?? [])
}

/**
 * A validator per field, by key, for a form library: each takes the value
 * and gives the refusal or `null`. `held` is by key too. The package depends on no form library;
 * an adapter of a few lines turns these into its schema.
 */
export function validators(
  fields: readonly Field[],
  held: Readonly<Record<string, FieldValue | null | undefined>> = {},
): Record<string, (value: FieldValue | null | undefined) => FieldRefusal | null> {
  return Object.fromEntries(
    fields.map((f) => [f.key, (v: FieldValue | null | undefined) => validate(f, v, held[f.key])]),
  )
}

function check(field: Field, value: FieldValue, held: FieldValue | null): FieldRule | null {
  const wrong: FieldRule = { rule: 'wrong_type', expected: field.type, got: value.type }
  switch (field.type) {
    case 'text': {
      if (value.type !== 'text') return wrong
      const length = lengthOf(value.value, field.min_length, field.max_length)
      if (length) return length
      const pattern = field.pattern == null ? null : compilePattern(field.pattern)
      return pattern && !pattern.test(value.value) ? { rule: 'pattern' } : null
    }
    case 'integer': {
      if (value.type !== 'integer' || !Number.isInteger(value.value)) return wrong
      const min = Math.max(field.min ?? -MAX_INTEGER, -MAX_INTEGER)
      const max = Math.min(field.max ?? MAX_INTEGER, MAX_INTEGER)
      if (value.value < min) return { rule: 'too_small', min: { type: 'integer', value: min } }
      if (value.value > max) return { rule: 'too_large', max: { type: 'integer', value: max } }
      return null
    }
    case 'decimal': {
      if (value.type !== 'decimal' || !isDecimal(value.value)) return wrong
      if (field.scale != null && scaleOf(value.value) > field.scale)
        return { rule: 'too_many_decimals', scale: field.scale }
      if (field.min != null && compareDecimal(value.value, field.min) < 0)
        return { rule: 'too_small', min: { type: 'decimal', value: field.min } }
      if (field.max != null && compareDecimal(value.value, field.max) > 0)
        return { rule: 'too_large', max: { type: 'decimal', value: field.max } }
      return null
    }
    case 'boolean':
      return value.type === 'boolean' ? null : wrong
    case 'date': {
      if (value.type !== 'date') return wrong
      const at = dateKey(value.value)
      if (at == null) return wrong
      for (const [min, max] of [
        [MIN_DATE, MAX_DATE],
        [field.min, field.max],
      ] as const) {
        if (min != null && at < dateKey(min)!) return { rule: 'too_small', min: { type: 'date', value: min } }
        if (max != null && at > dateKey(max)!) return { rule: 'too_large', max: { type: 'date', value: max } }
      }
      return null
    }
    case 'datetime': {
      if (value.type !== 'datetime') return wrong
      const at = readMoment(value.value)
      if (at == null) return wrong
      if (at.finer) return { rule: 'too_precise' }
      for (const [min, max] of [
        [MIN_DATETIME, MAX_DATETIME],
        [field.min, field.max],
      ] as const) {
        if (min != null && at.micros < readMoment(min)!.micros)
          return { rule: 'too_small', min: { type: 'datetime', value: min } }
        if (max != null && at.micros > readMoment(max)!.micros)
          return { rule: 'too_large', max: { type: 'datetime', value: max } }
      }
      return null
    }
    case 'email':
      if (value.type !== 'email') return wrong
      return (
        lengthOf(value.value, null, MAX_EMAIL) ?? (looksLikeEmail(value.value) ? null : { rule: 'not_email' })
      )
    case 'phone':
      if (value.type !== 'phone') return wrong
      return (
        lengthOf(value.value, null, MAX_PHONE) ?? (looksLikePhone(value.value) ? null : { rule: 'not_phone' })
      )
    case 'choice':
      if (value.type !== 'choice') return wrong
      return offered(field.options, value.value, held?.type === 'choice' && held.value === value.value)
    case 'multi_choice': {
      if (value.type !== 'multi_choice') return wrong
      const ids = value.value
      const counted = countOf(ids.length, field, MAX_CHOICES, 'too_few_choices', 'too_many_choices')
      if (counted) return counted
      for (const [i, id] of ids.entries()) {
        if (ids.slice(0, i).includes(id)) return { rule: 'repeated_choice', id }
        const refused = offered(field.options, id, held?.type === 'multi_choice' && held.value.includes(id))
        if (refused) return refused
      }
      return null
    }
    case 'reference':
      if (value.type !== 'reference') return wrong
      return value.value.kind === field.kind ? null : { rule: 'reference_kind', expected: field.kind }
    case 'multi_reference': {
      if (value.type !== 'multi_reference') return wrong
      const references = value.value
      const counted = countOf(
        references.length,
        field,
        MAX_REFERENCES,
        'too_few_references',
        'too_many_references',
      )
      if (counted) return counted
      for (const [i, reference] of references.entries()) {
        if (references.slice(0, i).some((r) => r.id === reference.id))
          return { rule: 'repeated_reference', id: reference.id }
        if (reference.kind !== field.kind) return { rule: 'reference_kind', expected: field.kind }
      }
      return null
    }
  }
}

/** The characters of `text`, as Rust counts them: one per code point. */
export const charactersOf = (text: string): number => Array.from(text).length

function lengthOf(
  text: string,
  min: number | null | undefined,
  max: number | null | undefined,
): FieldRule | null {
  const length = charactersOf(text)
  const most = Math.min(max ?? MAX_TEXT, MAX_TEXT)
  if (length === 0) return { rule: 'empty' }
  if (length > most) return { rule: 'too_long', max: most }
  if (min != null && length < min) return { rule: 'too_short', min }
  if (text.includes('\0')) return { rule: 'nul_character' }
  return null
}

/**
 * How many values a list holds against the field's `min` and `max`, its
 * most never more than `limit`: an empty list is no value, a count out of
 * bounds is refused with the type's own rule.
 */
function countOf(
  count: number,
  field: { min?: number | null; max?: number | null },
  limit: number,
  tooFew: 'too_few_choices' | 'too_few_references',
  tooMany: 'too_many_choices' | 'too_many_references',
): FieldRule | null {
  const most = Math.min(field.max ?? limit, limit)
  if (count === 0) return { rule: 'empty' }
  if (count > most) return { rule: tooMany, max: most }
  if (field.min != null && count < field.min) return { rule: tooFew, min: field.min }
  return null
}

function offered(options: readonly FieldChoice[], id: string, wasHeld: boolean): FieldRule | null {
  const option = options.find((o) => o.id === id)
  if (!option) return { rule: 'unknown_choice', id }
  if (option.archived && !wasHeld) return { rule: 'archived_choice', id }
  return null
}

// Rust's `char::is_whitespace`: Unicode's White_Space, which is not quite
// JavaScript's `\s` (it holds U+0085 and not U+FEFF).
const WHITE_SPACE = /[\t\n\v\f\r \u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]/u

/** Something, an `@`, and a host with a dot, with no space anywhere: the crate's email. */
export function looksLikeEmail(text: string): boolean {
  const at = text.indexOf('@')
  if (at < 0) return false
  return at > 0 && text.slice(at + 1).includes('.') && !WHITE_SPACE.test(text)
}

/** 7 to 15 digits, and nothing else but spaces and `+-().`: the crate's phone. */
export function looksLikePhone(text: string): boolean {
  const digits = text.replace(/[^0-9]/g, '').length
  return digits >= 7 && digits <= 15 && /^[0-9 +\-().]*$/.test(text)
}
