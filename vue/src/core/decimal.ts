// A decimal as the crate writes it — a string, so no digit is lost — read,
// compared and measured without ever becoming a float.

import { MAX_DECIMAL_TEXT } from './limits.js'

/** A decimal, read: its sign, and its digits with no leading or trailing zeros around the point. */
interface Read {
  negative: boolean
  whole: string
  fraction: string
}

const PLAIN = /^-?[0-9]+(\.[0-9]+)?$/

/** The largest whole part a decimal holds: 2⁹⁶ − 1. */
const MAX_WHOLE = '79228162514264337593543950335'

/**
 * Whether `text` is a decimal as the crate reads one: digits with an
 * optional sign and fraction, no exponent, no spaces, no `+`, at most
 * `MAX_DECIMAL_TEXT` characters, and a whole part a decimal holds.
 */
export function isDecimal(text: string): boolean {
  if (!PLAIN.test(text) || text.length > MAX_DECIMAL_TEXT) return false
  const { whole } = read(text)
  return whole.length < MAX_WHOLE.length || (whole.length === MAX_WHOLE.length && whole <= MAX_WHOLE)
}

function read(text: string): Read {
  const negative = text.startsWith('-')
  const [whole = '', fraction = ''] = (negative ? text.slice(1) : text).split('.')
  const w = whole.replace(/^0+/, '')
  const f = fraction.replace(/0+$/, '')
  // Zero has no sign.
  return { negative: negative && (w !== '' || f !== ''), whole: w, fraction: f }
}

/** The digits after the point of `text`, its trailing zeros not counted. */
export function scaleOf(text: string): number {
  return read(text).fraction.length
}

function compareMagnitude(a: Read, b: Read): number {
  if (a.whole.length !== b.whole.length) return a.whole.length < b.whole.length ? -1 : 1
  if (a.whole !== b.whole) return a.whole < b.whole ? -1 : 1
  const width = Math.max(a.fraction.length, b.fraction.length)
  const fa = a.fraction.padEnd(width, '0')
  const fb = b.fraction.padEnd(width, '0')
  return fa === fb ? 0 : fa < fb ? -1 : 1
}

/** `-1`, `0` or `1` as the decimal `a` is less than, equal to or more than `b`. */
export function compareDecimal(a: string, b: string): number {
  const x = read(a)
  const y = read(b)
  if (x.negative !== y.negative) return x.negative ? -1 : 1
  const m = compareMagnitude(x, y)
  return x.negative ? -m : m
}
