import { describe, expect, it } from 'vitest'
import fields from './contract/fixtures/fields.js'
import texts from './contract/fixtures/texts.js'
import values from './contract/fixtures/values.js'
import type { Field, FieldReference, FieldValue } from './contract/types.js'
import { mergeMessages, englishMessages } from './messages.js'
import { validate } from './validate.js'
import {
  cellText,
  changes,
  fromText,
  momentFromLocal,
  momentToLocal,
  refusalText,
  sameValue,
  toText,
  TEXT_TYPES,
  type Say,
  type SayOptions,
  type TextType,
} from './values.js'

const of = (key: string) => fields.find((f) => f.key === key)!
const say = { locale: 'en-US', timeZone: 'America/Mexico_City' }
const labels = {
  option: (_: Field, id: string) =>
    ({ '0193a4b2-7c00-7000-8000-000000000001': 'Small', '0193a4b2-7c00-7000-8000-000000000002': 'Large' })[
      id
    ] ?? '?',
  reference: (reference: FieldReference) =>
    ({ '0193a4b2-7c00-7000-8000-000000000001': 'Ana', '0193a4b2-7c00-7000-8000-000000000002': 'Luis' })[
      reference.id
    ] ?? '?',
}

describe('a cell', () => {
  it('says each type’s value', () => {
    expect(fields.map((f, i) => cellText(f, values[i], { ...say, labels }))).toEqual([
      'ABC-123',
      '4',
      '12.50',
      'Yes',
      'Dec 15, 2026',
      'Dec 15, 2026, 9:30 AM',
      'ana@example.com',
      '+52 (999) 123-4567',
      'Small',
      'Small and Large',
      'Ana',
      'Ana and Luis',
    ])
  })

  it('says nothing of no value, and an id when the host has no label', () => {
    expect(cellText(of('size'), null)).toBe('')
    expect(cellText(of('size'), { type: 'choice', value: 'x' })).toBe('x')
  })

  it('keeps every digit of a decimal', () => {
    expect(cellText(of('capacity'), { type: 'decimal', value: '1234567890123456.789012345678' }, say)).toBe(
      '1,234,567,890,123,456.789012345678',
    )
    expect(cellText(of('capacity'), { type: 'decimal', value: '1234.5' }, { locale: 'es-MX' })).toBe(
      '1,234.5',
    )
  })
})

/**
 * A host's own formats, as a host's translator says them in es-MX: a date
 * by its day, short month and year, a moment as its numeric day and 24-hour
 * time in the reader's zone, a number with exactly the digits asked for.
 * (A host hands its `d()` and `n()`; `Intl` stands in for them here.)
 */
const hostSay: Say = {
  date: (text) => {
    const [y, m, d] = text.split('-').map(Number) as [number, number, number]
    return new Intl.DateTimeFormat('es-MX', { day: 'numeric', month: 'short', year: 'numeric' }).format(
      new Date(y, m - 1, d),
    )
  },
  moment: (text) => {
    const at = new Date(text)
    const zone = { timeZone: 'America/Mexico_City' }
    const date = new Intl.DateTimeFormat('es-MX', {
      day: '2-digit',
      month: '2-digit',
      year: 'numeric',
      ...zone,
    })
    const time = new Intl.DateTimeFormat('es-MX', {
      hour: '2-digit',
      minute: '2-digit',
      hour12: false,
      ...zone,
    })
    return `${date.format(at)} ${time.format(at)}`
  },
  number: (value, digits) =>
    new Intl.NumberFormat('es-MX', {
      style: 'decimal',
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
    }).format(value),
}

describe('a cell in the host’s formats', () => {
  const read = (value: FieldValue) =>
    cellText(
      fields.find((f) => f.type === value.type)!,
      value,
      { say: hostSay, locale: 'es-MX', labels },
    )

  it('says a date and a moment as the host does, in the reader’s zone', () => {
    expect(read({ type: 'date', value: '2026-03-01' })).toBe('1 mar 2026')
    expect(read({ type: 'datetime', value: '2026-12-16T20:30:00Z' })).toBe('16/12/2026 14:30')
  })

  it('says a whole number grouped, as the host’s whole numbers are', () => {
    expect(read({ type: 'integer', value: 1234567 })).toBe('1,234,567')
    expect(read({ type: 'integer', value: 1234567 })).toBe(
      new Intl.NumberFormat('es-MX', { style: 'decimal', maximumFractionDigits: 0 }).format(1234567),
    )
  })

  it('keeps exactly a decimal’s own scale', () => {
    expect(read({ type: 'decimal', value: '12.50' })).toBe('12.50')
    expect(read({ type: 'decimal', value: '3' })).toBe('3')
    expect(read({ type: 'decimal', value: '-1234.5' })).toBe('-1,234.5')
    expect(read({ type: 'decimal', value: '-0012.50' })).toBe('-12.50')
  })

  it('keeps every digit of a decimal past a number’s, in the host’s signs', () => {
    expect(read({ type: 'decimal', value: '12345678901234567.25' })).toBe('12,345,678,901,234,567.25')
    expect(read({ type: 'decimal', value: '-0012345678901234567' })).toBe('-12,345,678,901,234,567')
    const german: Say = {
      number: (value, digits) =>
        new Intl.NumberFormat('de-DE', {
          minimumFractionDigits: digits,
          maximumFractionDigits: digits,
        }).format(value),
    }
    expect(cellText(of('capacity'), { type: 'decimal', value: '-1234567890123456.5' }, { say: german })).toBe(
      '-1.234.567.890.123.456,5',
    )
  })

  it('says the rest as the package does', () => {
    expect(read({ type: 'text', value: 'Norte' })).toBe('Norte')
    expect(read({ type: 'boolean', value: true })).toBe('Yes')
    expect(read({ type: 'multi_choice', value: ['0193a4b2-7c00-7000-8000-000000000001'] })).toBe('Small')
  })

  it('leaves to the package what the host does not say', () => {
    const onlyDates: SayOptions = { say: { date: () => 'a day' }, locale: 'en-US' }
    expect(cellText(of('registered'), { type: 'date', value: '2026-03-01' }, onlyDates)).toBe('a day')
    expect(cellText(of('axles'), { type: 'integer', value: 1234 }, onlyDates)).toBe('1,234')
  })

  it('says a refusal’s bound as the cell does', () => {
    const axles = of('axles')
    const refused = validate(axles, { type: 'integer', value: 10 })!
    expect(refusalText(refused, axles, { say: { number: (n) => `#${n}` } })).toBe('At most #9.')
  })
})

describe('a date before year 1', () => {
  it('is said as the date it is', () => {
    const date = fields.find((f) => f.type === 'date')!
    expect(cellText(date, { type: 'date', value: '-0044-03-15' }, say)).toBe('Mar 15, 45 BC')
    expect(cellText(date, { type: 'date', value: '-4713-11-24' }, say)).toBe('Nov 24, 4714 BC')
  })
})

describe('a refusal', () => {
  it('is said with its bound as the value is', () => {
    const axles = of('axles')
    const refused = validate(axles, { type: 'integer', value: 10 })!
    expect(refusalText(refused, axles)).toBe('At most 9.')
    const plate = of('plate')
    expect(refusalText(validate(plate, { type: 'text', value: 'AB' })!, plate)).toBe('At least 3 characters.')
    expect(refusalText(validate(axles, { type: 'text', value: '1' })!, axles)).toBe('Expected: whole number.')
  })

  it('is said in the host’s words', () => {
    const messages = mergeMessages(englishMessages, { refused: { required: 'Obligatorio.' } })
    expect(refusalText({ field: 'plate', rule: 'required' }, of('plate'), { messages })).toBe('Obligatorio.')
    expect(messages.refused.empty).toBe(englishMessages.refused.empty)
  })
})

describe('an input’s text', () => {
  it('reads as a value of its type, and back', () => {
    for (const v of values)
      if ((TEXT_TYPES as readonly string[]).includes(v.type))
        expect(fromText(v.type as (typeof TEXT_TYPES)[number], toText(v))).toEqual(v)
  })

  for (const { type, text, read } of texts)
    it(`reads as the crate reads it: ${type} ${JSON.stringify(text)}`, () => {
      const value = fromText(type as TextType, text)
      if (read === 'unreadable') expect(value).toBeUndefined()
      else if (read === null) expect(value).toBeNull()
      // The same value: a decimal by its number, a moment by its instant,
      // whichever way each writes it.
      else expect([value, sameValue(value, read)]).toEqual([expect.objectContaining({ type }), true])
    })

  it('reads blank as none, and what is no value of the type as undefined', () => {
    expect(fromText('integer', '  ')).toBeNull()
    expect(fromText('integer', '1.5')).toBeUndefined()
    expect(fromText('integer', '9007199254740992')).toBeUndefined()
    expect(fromText('decimal', '1,5')).toBeUndefined()
    expect(fromText('date', '2026-02-30')).toBeUndefined()
    expect(fromText('email', ' ana@example.com ')).toEqual({ type: 'email', value: 'ana@example.com' })
    expect(fromText('text', ' kept as typed ')).toEqual({ type: 'text', value: ' kept as typed ' })
  })

  it('of a local moment is written in UTC, and shown back', () => {
    const utc = momentFromLocal('2026-12-15T09:30')!
    expect(utc).toMatch(/^2026-12-1[45]T\d{2}:30:00Z$/)
    expect(momentToLocal(utc)).toBe('2026-12-15T09:30')
    expect(momentFromLocal('yesterday')).toBeUndefined()
  })
})

describe('a record’s changes', () => {
  const [plate, axles, capacity] = fields as [Field, Field, Field]
  const held: Record<string, FieldValue> = {
    [plate.id]: { type: 'text', value: 'ABC-123' },
    [capacity.id]: { type: 'decimal', value: '12.5' },
  }

  it('are the fields whose value changed, a cleared one as null', () => {
    const now = {
      [plate.id]: null,
      [axles.id]: { type: 'integer', value: 3 } as FieldValue,
      [capacity.id]: { type: 'decimal', value: '12.50' } as FieldValue,
    }
    expect(changes(fields, now, held)).toEqual([
      [plate.id, null],
      [axles.id, { type: 'integer', value: 3 }],
    ])
  })

  it('of a record created are every value given', () => {
    expect(changes(fields, { [axles.id]: { type: 'integer', value: 3 } })).toEqual([
      [axles.id, { type: 'integer', value: 3 }],
    ])
  })

  it('compare a moment by its instant and options in their order', () => {
    expect(
      sameValue(
        { type: 'datetime', value: '2030-01-01T05:00:00+05:00' },
        { type: 'datetime', value: '2030-01-01T00:00:00Z' },
      ),
    ).toBe(true)
    expect(
      sameValue({ type: 'multi_choice', value: ['a', 'b'] }, { type: 'multi_choice', value: ['b', 'a'] }),
    ).toBe(false)
    expect(
      sameValue(
        { type: 'reference', value: { kind: 'user', id: 'a' } },
        { type: 'reference', value: { kind: 'file', id: 'a' } },
      ),
    ).toBe(false)
    const files = (...ids: string[]) =>
      ({ type: 'multi_reference', value: ids.map((id) => ({ kind: 'file', id })) }) as const
    expect(sameValue(files('a', 'b'), files('a', 'b'))).toBe(true)
    expect(sameValue(files('a', 'b'), files('b', 'a'))).toBe(false)
    expect(sameValue(files('a'), files('a', 'b'))).toBe(false)
    expect(sameValue(null, undefined)).toBe(true)
    expect(sameValue({ type: 'integer', value: 1 }, { type: 'decimal', value: '1' })).toBe(false)
  })
})
