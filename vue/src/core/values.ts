// A value, as a form and a listing handle it: whether two are the same,
// what a cell says, how it reads from an input's text and back, and which
// of a record's values are to be sent.

import type { Field, FieldRefusal, FieldReference, FieldValue } from './contract/types.js'
import { compareDecimal, isDecimal } from './decimal.js'
import { MAX_INTEGER } from './limits.js'
import { englishMessages, fill, type Messages } from './messages.js'
import { dateKey, readDate, readMoment } from './moments.js'

/** What only the host knows to say of a value: an option's label, a referenced row's name. */
export interface Labels {
  /** The label of the option `id` of `field`. */
  option?: (field: Field, id: string) => string
  /** The name of the row `reference` points at. */
  reference?: (reference: FieldReference, field: Field) => string
}

/**
 * How the host says a date, a moment and a number, in its own formats —
 * its translator's `d()` and `n()` — rather than the package's `Intl`.
 * Each one left out is said by the package, in `locale`.
 */
export interface Say {
  /** A date, as the crate writes it: `YYYY-MM-DD` (a negative year with a leading `-`). */
  date?: (date: string) => string
  /** A moment, as the crate writes it: RFC 3339, with its offset. */
  moment?: (moment: string) => string
  /**
   * A number, with exactly `fractionDigits` digits after the point: a whole
   * number with none, a decimal with as many as it is written with (`12.50`
   * with two). A decimal of more digits than a JavaScript number holds
   * exactly (15) is said with the signs this says `-1234567.5` with, one
   * digit after the point — its group, its point, its minus — around its
   * own digits, every one kept.
   */
  number?: (value: number, fractionDigits: number) => string
}

/** How a value is said: in which locale, in which time zone, in whose words and formats. */
export interface SayOptions {
  labels?: Labels
  /** A BCP 47 locale; the runtime's when left out. */
  locale?: string
  /** The IANA time zone a moment is said in; the runtime's when left out. */
  timeZone?: string
  messages?: Messages
  /** The host's formats for a date, a moment and a number. */
  say?: Say
}

/** Whether `a` and `b` are the same value: a decimal by its number, a moment by its instant. */
export function sameValue(a: FieldValue | null | undefined, b: FieldValue | null | undefined): boolean {
  if (a == null || b == null) return a == null && b == null
  if (a.type !== b.type) return false
  switch (a.type) {
    case 'decimal':
      return (
        isDecimal(a.value) && isDecimal(b.value as string) && compareDecimal(a.value, b.value as string) === 0
      )
    case 'datetime': {
      const x = readMoment(a.value)
      const y = readMoment(b.value as string)
      return x != null && y != null ? x.micros === y.micros : a.value === b.value
    }
    case 'multi_choice': {
      const other = b.value as string[]
      return a.value.length === other.length && a.value.every((id, i) => id === other[i])
    }
    case 'reference': {
      const other = b.value as FieldReference
      return a.value.kind === other.kind && a.value.id === other.id
    }
    case 'multi_reference': {
      const other = b.value as FieldReference[]
      return (
        a.value.length === other.length &&
        a.value.every((r, i) => r.kind === other[i]!.kind && r.id === other[i]!.id)
      )
    }
    default:
      return a.value === b.value
  }
}

/** What a cell of a listing says of `value` for `field`: nothing for no value. */
export function cellText(
  field: Field,
  value: FieldValue | null | undefined,
  options: SayOptions = {},
): string {
  if (value == null) return ''
  const messages = options.messages ?? englishMessages
  const option = (id: string) => options.labels?.option?.(field, id) ?? id
  switch (value.type) {
    case 'text':
    case 'email':
    case 'phone':
      return value.value
    case 'integer':
      return options.say?.number
        ? options.say.number(value.value, 0)
        : new Intl.NumberFormat(options.locale).format(value.value)
    case 'decimal':
      return options.say?.number
        ? saidDecimal(value.value, options.say.number)
        : decimalText(value.value, options.locale)
    case 'boolean':
      return value.value ? messages.yes : messages.no
    case 'date':
      return options.say?.date ? options.say.date(value.value) : dateText(value.value, options.locale)
    case 'datetime':
      return options.say?.moment
        ? options.say.moment(value.value)
        : momentText(value.value, options.locale, options.timeZone)
    case 'choice':
      return option(value.value)
    case 'multi_choice':
      return new Intl.ListFormat(options.locale, { type: 'conjunction' }).format(value.value.map(option))
    case 'reference':
      return options.labels?.reference?.(value.value, field) ?? value.value.id
    case 'multi_reference':
      return new Intl.ListFormat(options.locale, { type: 'conjunction' }).format(
        value.value.map((r) => options.labels?.reference?.(r, field) ?? r.id),
      )
  }
}

/** A decimal said in `locale`, every digit of it kept. */
function decimalText(text: string, locale?: string): string {
  if (!isDecimal(text)) return text
  const fraction = text.split('.')[1]?.length ?? 0
  // A numeric string is formatted exactly, with no trip through a float.
  const exact = text as unknown as number
  return new Intl.NumberFormat(locale, {
    minimumFractionDigits: fraction,
    maximumFractionDigits: fraction,
  }).format(exact)
}

/** The digits a JavaScript number carries exactly, whatever they are. */
const EXACT_DIGITS = 15
/** What the signs of a number are read off: a minus, a group, a point. */
const SIGNS = /^(\D*)1(\D*)234\D*567(\D*)5\D*$/

/**
 * A decimal said through the host's `number`, every digit kept and none
 * forced: `12.50` stays `12.50`. Within a number's exact digits, as the
 * number; past them — the crate takes up to 30 characters — its own digits,
 * grouped and pointed with the signs `number` says.
 */
function saidDecimal(text: string, number: NonNullable<Say['number']>): string {
  if (!isDecimal(text)) return text
  const negative = text.startsWith('-')
  const [rawWhole = '', fraction = ''] = (negative ? text.slice(1) : text).split('.')
  const whole = rawWhole.replace(/^0+(?=\d)/, '')
  if (whole.length + fraction.length <= EXACT_DIGITS) return number(Number(text), fraction.length)
  const [, minus = '-', group = '', point = '.'] = SIGNS.exec(number(-1234567.5, 1)) ?? []
  const grouped = whole.replace(/\B(?=(\d{3})+(?!\d))/g, group)
  return `${negative ? minus : ''}${grouped}${fraction ? point + fraction : ''}`
}

function dateText(text: string, locale?: string): string {
  const d = readDate(text)
  if (d == null) return text
  const at = new Date(0)
  at.setUTCFullYear(d.year, d.month - 1, d.day)
  // A date before year 1 names its era: `medium` alone says 45 BC as 45.
  const style: Intl.DateTimeFormatOptions =
    d.year < 1 ? { year: 'numeric', month: 'short', day: 'numeric', era: 'short' } : { dateStyle: 'medium' }
  return new Intl.DateTimeFormat(locale, { ...style, timeZone: 'UTC' }).format(at)
}

function momentText(text: string, locale?: string, timeZone?: string): string {
  const at = readMoment(text)
  if (at == null) return text
  return new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'short', timeZone }).format(
    new Date(Number(at.micros / 1000n)),
  )
}

/**
 * Why `refusal` refuses, in `options.messages`' words: a bound said as its
 * value is (`At most 9.`), the type and kind named.
 */
export function refusalText(refusal: FieldRefusal, field: Field, options: SayOptions = {}): string {
  const messages = options.messages ?? englishMessages
  const text = messages.refused[refusal.rule]
  const say = (v: FieldValue) => cellText(field, v, options)
  switch (refusal.rule) {
    case 'too_small':
      return fill(text, { min: say(refusal.min) })
    case 'too_large':
      return fill(text, { max: say(refusal.max) })
    case 'wrong_type':
      return fill(text, { expected: messages.types[refusal.expected], got: messages.types[refusal.got] })
    case 'too_short':
    case 'too_few_choices':
    case 'too_few_references':
      return fill(text, { min: refusal.min })
    case 'too_long':
    case 'too_many_choices':
    case 'too_many_references':
      return fill(text, { max: refusal.max })
    case 'too_many_decimals':
      return fill(text, { scale: refusal.scale })
    case 'reference_kind':
      return fill(text, { expected: refusal.expected })
    default:
      return text
  }
}

/** The types a person enters as text: their value reads from an input's text (`fromText`). */
export const TEXT_TYPES = ['text', 'integer', 'decimal', 'date', 'datetime', 'email', 'phone'] as const
/** A type a person enters as text. */
export type TextType = (typeof TEXT_TYPES)[number]

/** The value an input's text is: `null` for none (a blank text), or `undefined` when it is no value of the type. */
export function fromText(type: TextType, text: string): FieldValue | null | undefined {
  const t = text.trim()
  if (t === '') return null
  switch (type) {
    case 'text':
      return { type, value: text }
    case 'email':
    case 'phone':
      return { type, value: t }
    case 'integer': {
      const n = Number(t)
      return /^-?[0-9]+$/.test(t) && Math.abs(n) <= MAX_INTEGER ? { type, value: n } : undefined
    }
    case 'decimal':
      return isDecimal(t) ? { type, value: t } : undefined
    case 'date':
      return /^[0-9]{4}-[0-9]{2}-[0-9]{2}$/.test(t) && dateKey(t) != null ? { type, value: t } : undefined
    case 'datetime':
      return readMoment(t) != null ? { type, value: t } : undefined
  }
}

/** The text an input shows for `value`: what `fromText` reads back as it. */
export function toText(value: FieldValue | null | undefined): string {
  if (value == null) return ''
  switch (value.type) {
    case 'integer':
      return String(value.value)
    case 'text':
    case 'decimal':
    case 'date':
    case 'datetime':
    case 'email':
    case 'phone':
      return value.value
    case 'boolean':
      return value.value ? 'true' : 'false'
    case 'choice':
      return value.value
    case 'multi_choice':
      return value.value.join(',')
    case 'reference':
      return `${value.value.kind}:${value.value.id}`
    case 'multi_reference':
      return value.value.map((r) => `${r.kind}:${r.id}`).join(',')
  }
}

/**
 * The moment a browser's `<input type="datetime-local">` says
 * (`2026-12-15T09:30`), in the runtime's time zone, as the crate writes it,
 * in UTC; `undefined` when it says none.
 */
export function momentFromLocal(text: string): string | undefined {
  if (!/^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}(:[0-9]{2}(\.[0-9]{1,3})?)?$/.test(text))
    return undefined
  const at = new Date(text)
  return Number.isNaN(at.getTime()) ? undefined : at.toISOString().replace('.000Z', 'Z')
}

/** What a `<input type="datetime-local">` shows for the moment `text`, in the runtime's time zone. */
export function momentToLocal(text: string): string {
  const at = readMoment(text)
  if (at == null) return ''
  const d = new Date(Number(at.micros / 1000n))
  const pad = (n: number, w = 2) => String(n).padStart(w, '0')
  return `${pad(d.getFullYear(), 4)}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`
}

/**
 * The writes that take a record from `held` to `values`: each field whose
 * value changed, with its new value or `null` to clear it — what the crate's
 * `Values::write` takes, in the order of `fields`. A record created holds
 * nothing, so every value given is a change.
 */
export function changes(
  fields: readonly Field[],
  values: Readonly<Record<string, FieldValue | null | undefined>>,
  held: Readonly<Record<string, FieldValue | null | undefined>> = {},
): Array<[string, FieldValue | null]> {
  return fields.flatMap((f): Array<[string, FieldValue | null]> =>
    f.id in values && !sameValue(values[f.id], held[f.id]) ? [[f.id, values[f.id] ?? null]] : [],
  )
}
