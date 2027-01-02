import { describe, expect, it } from 'vitest'
import fields from './contract/fixtures/fields.js'
import problems from './contract/fixtures/problems.js'
import type { Field } from './contract/types.js'
import {
  FIELD_TYPES,
  addOption,
  archiveOption,
  changeType,
  defaultField,
  definitionProblems,
  moveOption,
  newField,
  settingsOf,
  validateDefault,
  withSetting,
} from './editor.js'
import { problemText } from './messages.js'

describe('the settings of a type', () => {
  it('are the keys its definition has in the crate’s JSON', () => {
    for (const f of fields) {
      const keys = Object.keys(f).filter((k) => !['id', 'key', 'required', 'type'].includes(k))
      expect([
        f.type,
        settingsOf(f.type)
          .map((s) => s.name)
          .sort(),
      ]).toEqual([f.type, keys.sort()])
    }
  })

  it('bound a count where the crate does', () => {
    expect(settingsOf('text').find((s) => s.name === 'max_length')!.most).toBe(512)
    expect(settingsOf('multi_choice').find((s) => s.name === 'max')!.most).toBe(64)
    expect(settingsOf('boolean')).toEqual([])
  })
})

describe('a definition edited', () => {
  it('starts with no setting, and no problem but what it lacks', () => {
    const lacking = FIELD_TYPES.map((t) => [
      t,
      definitionProblems(newField('f', 'f', t)).map((p) => p.problem),
    ])
    expect(Object.fromEntries(lacking)).toEqual({
      text: [],
      integer: [],
      decimal: [],
      boolean: [],
      date: [],
      datetime: [],
      email: [],
      phone: [],
      choice: ['no_options'],
      multi_choice: ['no_options'],
      reference: ['no_kind'],
      multi_reference: ['no_kind'],
    })
  })

  it('changes type keeping its key, whether it is required and its options between choices', () => {
    const size = fields.find((f) => f.type === 'choice')!
    const many = changeType(size, 'multi_choice')
    expect(many).toMatchObject({
      key: 'size',
      type: 'multi_choice',
      options: 'options' in size ? size.options : [],
    })
    const plate = fields[0]!
    expect(changeType(plate, 'integer')).toEqual({
      id: plate.id,
      key: 'plate',
      required: true,
      type: 'integer',
    })
  })

  it('sets and leaves out a setting', () => {
    const f = withSetting(newField('f', 'f', 'integer'), 'min', 3)
    expect(f).toMatchObject({ min: 3 })
    expect('min' in withSetting(f, 'min', null)).toBe(false)
  })

  it('adds, archives, restores and moves an option', () => {
    let f = newField('f', 'f', 'choice')
    f = addOption(addOption(f, 'a'), 'b')
    f = archiveOption(f, 'a')
    expect('options' in f && f.options).toEqual([
      { id: 'a', archived: true },
      { id: 'b', archived: false },
    ])
    f = moveOption(archiveOption(f, 'a', false), 'b', 0)
    expect('options' in f && f.options.map((o) => o.id)).toEqual(['b', 'a'])
  })

  it('names what it contradicts', () => {
    const bad: Field[] = [
      { id: 'f', key: '', type: 'text', min_length: 5, max_length: 3, pattern: '(' },
      { id: 'f', key: 'Bad Key', type: 'decimal', min: '2', max: '1.5' },
      { id: 'f', key: 'k', type: 'date', min: '2026-13-01' },
      { id: 'f', key: 'k', type: 'choice', options: [{ id: 'a' }, { id: 'a' }] },
      { id: 'f', key: 'k', type: 'reference', kind: 'Users' },
      { id: 'f', key: 'k', type: 'multi_choice', options: [{ id: 'a' }], min: 65 },
      { id: 'f', key: 'k', type: 'multi_reference', kind: 'file', min: 3, max: 2 },
      { id: 'f', key: 'k', type: 'multi_reference', kind: 'file', max: 65 },
      { id: 'f', key: 'k', type: 'text', pattern: 'a\0' },
    ]
    expect(bad.map((f) => definitionProblems(f).map((p) => `${p.setting}:${p.problem}`))).toEqual([
      ['key:no_key', 'min_length:min_above_max', 'pattern:bad_pattern'],
      ['key:bad_key', 'min:min_above_max'],
      ['min:bad_bound'],
      ['options:repeated_option'],
      ['kind:bad_kind'],
      ['min:too_long'],
      ['min:min_above_max'],
      ['max:too_long'],
      ['pattern:bad_pattern'],
    ])
    expect(problemText({ setting: 'min', problem: 'too_long', max: 64 })).toBe('At most 64.')
  })
})

describe('a default', () => {
  it('is entered as a value of the field, never required, and no archived option', () => {
    const plate = fields[0]!
    expect(defaultField(plate).required).toBe(false)
    expect(validateDefault(plate, null)).toBeNull()
    const size = fields.find((f) => f.type === 'choice')!
    expect(
      validateDefault(size, { type: 'choice', value: '0193a4b2-7c00-7000-8000-000000000003' }),
    ).toMatchObject({
      rule: 'archived_choice',
    })
  })
})

describe('the problems of a definition', () => {
  for (const { case: name, field, problems: found } of problems)
    it(`are the crate’s, in its order: ${name}`, () => {
      expect(definitionProblems(field)).toEqual(found)
    })
})
