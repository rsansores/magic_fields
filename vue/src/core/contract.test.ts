import { describe, expect, it } from 'vitest'
import fields from './contract/fixtures/fields.js'
import limits from './contract/fixtures/limits.js'
import values from './contract/fixtures/values.js'
import * as ours from './limits.js'
import { FIELD_TYPES } from './editor.js'
import { validate } from './validate.js'

// The fixtures are checked field for field against the generated types by
// the type-check (`satisfies`); here, what a type cannot say.

describe('what the crate serializes', () => {
  it('has a field and a value of every type, in the editor’s order', () => {
    expect(fields.map((f) => f.type)).toEqual(FIELD_TYPES)
    expect(values.map((v) => v.type)).toEqual(FIELD_TYPES)
  })

  it('is taken by the package as the crate takes it', () => {
    for (const [i, field] of fields.entries())
      expect([field.key, validate(field, values[i])]).toEqual([field.key, null])
  })

  it('bounds what a field holds where the package does', () => {
    const value = (v: unknown) => (typeof v === 'object' && v && 'value' in v ? v.value : v)
    const crate = Object.fromEntries(Object.entries(limits).map(([k, v]) => [k, value(v)]))
    // The size of a compiled pattern is Rust's `regex`'s measure: JavaScript has none.
    const held = Object.fromEntries(Object.entries(crate).filter(([k]) => k !== 'PATTERN_SIZE_LIMIT'))
    const package_ = Object.fromEntries(Object.entries(ours).filter(([k]) => k in held))
    expect(package_).toEqual(held)
  })
})
