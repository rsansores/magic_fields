// A date and a moment as the crate writes them — `YYYY-MM-DD`, RFC 3339 —
// read into what compares: a date by its parts, a moment by its
// microseconds since 1970 in UTC (a `bigint`: a `Date` holds milliseconds).

const DATE = /^(-?)(\d{4,6})-(\d{2})-(\d{2})$/
const MOMENT =
  /^(\d{4})-(\d{2})-(\d{2})[Tt](\d{2}):(\d{2}):(\d{2})(?:\.(\d{1,9}))?(?:([Zz])|([+-])(\d{2}):(\d{2}))$/

/** A date read: its year (negative before year 1), its month from 1 and its day. */
export interface DateParts {
  year: number
  month: number
  day: number
}

/** The date `text` read into its parts, or `null` when it is none. */
export function readDate(text: string): DateParts | null {
  const m = DATE.exec(text)
  if (!m) return null
  const year = Number(m[2]) * (m[1] ? -1 : 1)
  const month = Number(m[3])
  const day = Number(m[4])
  if (month < 1 || month > 12 || day < 1 || day > daysIn(year, month)) return null
  return { year, month, day }
}

/** The date `text`, as a number that orders as the dates do, or `null` when it is none. */
export function dateKey(text: string): number | null {
  const d = readDate(text)
  return d && (d.year * 100 + d.month) * 100 + d.day
}

function daysIn(year: number, month: number): number {
  const leap = (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0
  return [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1]!
}

/** A moment read: its microseconds since 1970 in UTC, and whether it is finer than a microsecond. */
export interface Moment {
  micros: bigint
  finer: boolean
}

/** The moment `text` (RFC 3339), or `null` when it is none. */
export function readMoment(text: string): Moment | null {
  const m = MOMENT.exec(text)
  if (!m) return null
  const [year, month, day, hour, minute, second] = m.slice(1, 7).map(Number) as [
    number,
    number,
    number,
    number,
    number,
    number,
  ]
  if (month < 1 || month > 12 || day < 1 || day > daysIn(year, month)) return null
  if (hour > 23 || minute > 59 || second > 59) return null
  const fraction = (m[7] ?? '').padEnd(9, '0')
  const offset = m[8] ? 0 : (m[9] === '-' ? -1 : 1) * (Number(m[10]) * 60 + Number(m[11]))
  if (!m[8] && (Number(m[10]) > 23 || Number(m[11]) > 59)) return null
  const utc = new Date(0)
  utc.setUTCFullYear(year, month - 1, day)
  utc.setUTCHours(hour, minute - offset, second, 0)
  const micros = BigInt(utc.getTime()) * 1000n + BigInt(fraction.slice(0, 6))
  return { micros, finer: fraction.slice(6) !== '000' }
}
