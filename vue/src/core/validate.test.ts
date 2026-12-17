import { describe, expect, it } from 'vitest'
import verdicts from './contract/fixtures/verdicts.js'
import fields from './contract/fixtures/fields.js'
import type { Field } from './contract/types.js'
import { looksLikeEmail, looksLikePhone, validate, validateRecord, validators } from './validate.js'

describe('the package’s checks', () => {
  for (const { case: name, field, value, held, refused } of verdicts)
    it(`refuse what the crate refuses, as it does: ${name}`, () => {
      expect(validate(field, value, held)).toEqual(refused)
    })

  it('break every rule the crate checks before the database', () => {
    const rules = new Set(verdicts.flatMap((v) => (v.refused ? [v.refused.rule] : [])))
    expect(rules.size).toBe(22)
  })
})

describe('a value the crate would not read', () => {
  const of = (type: Field['type']) => fields.find((f) => f.type === type)!

  it('is no value of the type', () => {
    for (const [type, value] of [
      ['integer', 2.5],
      ['decimal', '1e3'],
      ['date', '2026-02-30'],
      ['datetime', '2026-12-15 09:30'],
    ] as const)
      expect(validate(of(type), { type, value } as never)).toMatchObject({
        rule: 'wrong_type',
        expected: type,
        got: type,
      })
  })
})

describe('a pattern JavaScript cannot read', () => {
  it('is left to the crate', () => {
    const field: Field = { id: 'f', key: 'f', type: 'text', pattern: '(?i)abc' }
    expect(validate(field, { type: 'text', value: 'zzz' })).toBeNull()
  })
})

describe('a record', () => {
  it('is refused field by field, in the fields’ order, a field left out as one with no value', () => {
    const [plate, axles] = fields as [Field, Field]
    expect(validateRecord([plate, axles], { [axles.id]: { type: 'integer', value: 99 } })).toEqual([
      { field: 'plate', rule: 'required' },
      { field: 'axles', rule: 'too_large', max: { type: 'integer', value: 9 } },
    ])
  })

  it('is checked by key, by a validator a form library wraps', () => {
    const check = validators(fields)
    expect(Object.keys(check)).toEqual(fields.map((f) => f.key))
    expect(check.plate!(null)).toEqual({ field: 'plate', rule: 'required' })
    expect(check.plate!({ type: 'text', value: 'ABC-123' })).toBeNull()
  })

  it('keeps an archived option the record held', () => {
    const size = fields.find((f) => f.key === 'size')!
    const old = '0193a4b2-7c00-7000-8000-000000000003'
    const chose = { type: 'choice', value: old } as const
    expect(validateRecord([size], { [size.id]: chose }, { [size.id]: chose })).toEqual([])
    expect(validators([size], { [size.key]: chose }).size!(chose)).toBeNull()
  })
})

describe('an email and a phone', () => {
  it('look like the crate’s', () => {
    expect(looksLikeEmail('a@b.c')).toBe(true)
    expect(looksLikeEmail('a@b')).toBe(false)
    expect(looksLikePhone('(999) 123 4567')).toBe(true)
    expect(looksLikePhone('123456')).toBe(false)
  })
})
