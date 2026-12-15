import { describe, expect, it } from 'vitest'
import { compareDecimal, isDecimal, scaleOf } from './decimal.js'
import { dateKey, readMoment } from './moments.js'

describe('a decimal', () => {
  it('is read as the crate reads it', () => {
    for (const yes of [
      '0',
      '-0',
      '12.50',
      '-1234567890123456.789012345678',
      '0.1234567890123456789012345678',
      '12345678901234567890123456789',
      '79228162514264337593543950335',
    ])
      expect([yes, isDecimal(yes)]).toEqual([yes, true])
    for (const no of [
      '',
      '+1',
      '1.',
      '.5',
      '1e3',
      ' 1',
      '1,5',
      '0.12345678901234567890123456789',
      '79228162514264337593543950336',
    ])
      expect([no, isDecimal(no)]).toEqual([no, false])
  })

  it('compares by its number, never through a float', () => {
    expect(compareDecimal('12.5', '12.50')).toBe(0)
    expect(compareDecimal('-0', '0')).toBe(0)
    expect(compareDecimal('0.1', '0.10000000000000000001')).toBe(-1)
    expect(compareDecimal('-2', '-10')).toBe(1)
    expect(compareDecimal('100', '99.999')).toBe(1)
    expect(compareDecimal('-0.5', '0.4')).toBe(-1)
  })

  it('counts its decimals without its trailing zeros', () => {
    expect(scaleOf('1.2500')).toBe(2)
    expect(scaleOf('100')).toBe(0)
  })
})

describe('a date and a moment', () => {
  it('order as they are', () => {
    expect(dateKey('-0044-03-15')! < dateKey('0001-01-01')!).toBe(true)
    expect(dateKey('2024-02-29')).not.toBeNull()
    expect(dateKey('2023-02-29')).toBeNull()
    const a = readMoment('2030-01-01T05:00:00+05:00')!
    const b = readMoment('2030-01-01T00:00:00Z')!
    expect(a.micros).toBe(b.micros)
    expect(
      readMoment('2026-12-15T09:30:00.000001Z')!.micros - readMoment('2026-12-15T09:30:00Z')!.micros,
    ).toBe(1n)
    expect(readMoment('2026-12-15T09:30:00.0000005Z')!.finer).toBe(true)
    expect(readMoment('2026-12-15T09:30:00.123456000Z')!.finer).toBe(false)
    expect(readMoment('0000-01-01T00:00:00Z')).not.toBeNull()
    for (const no of ['2026-12-15', '2026-12-15T25:00:00Z', '2026-12-15T09:30:00'])
      expect(readMoment(no)).toBeNull()
  })
})
