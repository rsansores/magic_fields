import { nextTick, ref } from 'vue'
import { describe, expect, it } from 'vitest'
import fields from '../core/contract/fixtures/fields.js'
import type { FieldValue } from '../core/contract/types.js'
import { useField } from './useField.js'
import { useRecordFields } from './useRecordFields.js'

const of = (key: string) => fields.find((f) => f.key === key)!
const A = '0193a4b2-7c00-7000-8000-000000000001'
const B = '0193a4b2-7c00-7000-8000-000000000002'
const OLD = '0193a4b2-7c00-7000-8000-000000000003'

describe('a field’s state', () => {
  it('is empty, refused and said as its value is', () => {
    const value = ref<FieldValue | null>(null)
    const state = useField(of('plate'), value)
    expect([state.empty.value, state.refusal.value?.rule, state.refusalText.value]).toEqual([
      true,
      'required',
      'A value is required.',
    ])
    state.set({ type: 'text', value: 'ABC-123' })
    expect([state.empty.value, state.refusal.value, state.cellText.value]).toEqual([false, null, 'ABC-123'])
    state.clear()
    expect(value.value).toBeNull()
  })

  it('changes from what the record holds, and resets to the default', () => {
    const value = ref<FieldValue | null>({ type: 'integer', value: 3 })
    const state = useField(of('axles'), value, {
      held: { type: 'integer', value: 3 },
      default: { type: 'integer', value: 2 },
    })
    expect([state.changed.value, state.isDefault.value]).toEqual([false, false])
    state.reset()
    expect([value.value, state.changed.value, state.isDefault.value]).toEqual([
      { type: 'integer', value: 2 },
      true,
      true,
    ])
  })

  it('chooses one option of a choice, and some of a multiple choice, none being no value', () => {
    const one = ref<FieldValue | null>(null)
    const size = useField(of('size'), one)
    size.toggle(A)
    size.toggle(B)
    expect(one.value).toEqual({ type: 'choice', value: B })
    size.toggle(B)
    expect(one.value).toBeNull()

    const many = ref<FieldValue | null>(null)
    const uses = useField(of('uses'), many)
    uses.toggle(A)
    uses.toggle(B)
    uses.toggle(A, true)
    expect([many.value, uses.chosen.value]).toEqual([{ type: 'multi_choice', value: [A, B] }, [A, B]])
    uses.toggle(A)
    uses.toggle(B)
    expect(many.value).toBeNull()
  })

  it('chooses the row of a reference, and some of several, of the field’s kind', () => {
    const one = ref<FieldValue | null>(null)
    const driver = useField(of('driver'), one)
    driver.toggle(A)
    driver.toggle(B)
    expect([one.value, driver.chosen.value]).toEqual([
      { type: 'reference', value: { kind: 'user', id: B } },
      [B],
    ])
    driver.toggle(B)
    expect(one.value).toBeNull()

    const many = ref<FieldValue | null>(null)
    const photos = useField(of('photos'), many)
    photos.toggle(A)
    photos.toggle(B)
    photos.toggle(A, true)
    expect([many.value, photos.chosen.value]).toEqual([
      {
        type: 'multi_reference',
        value: [
          { kind: 'file', id: A },
          { kind: 'file', id: B },
        ],
      },
      [A, B],
    ])
    photos.toggle(A)
    photos.toggle(B)
    expect(many.value).toBeNull()
  })

  it('offers an archived option only to the record that holds it', () => {
    expect(useField(of('size'), ref(null)).offered.value.map((o) => o.id)).toEqual([A, B])
    const held: FieldValue = { type: 'multi_choice', value: [OLD] }
    expect(
      useField(of('uses'), ref<FieldValue | null>(held), { held }).offered.value.map((o) => o.id),
    ).toEqual([A, B, OLD])
  })
})

describe('a record’s fields', () => {
  it('start from the defaults when it is created, and send what was given', () => {
    const axles = of('axles')
    const record = useRecordFields(fields, { defaults: { [axles.id]: { type: 'integer', value: 2 } } })
    expect(record.values[axles.id]).toEqual({ type: 'integer', value: 2 })
    expect(record.refusals.value.map((r) => r.field)).toEqual(['plate'])
    record.state(of('plate').id).set({ type: 'text', value: 'ABC-123' })
    expect(record.valid.value).toBe(true)
    expect(record.changes.value.map(([id]) => id)).toEqual([of('plate').id, axles.id])
  })

  it('start from what it holds, send only what changed, and start again when that changes', async () => {
    const plate = of('plate')
    const held = ref<Record<string, FieldValue>>({ [plate.id]: { type: 'text', value: 'ABC-123' } })
    const record = useRecordFields(fields, { held })
    expect(record.changes.value).toEqual([])
    const state = record.state(plate.id)
    expect(state).toBe(record.state(plate.id))
    state.set({ type: 'text', value: 'XYZ-999' })
    expect(state.changed.value).toBe(true)
    expect(record.changes.value).toEqual([[plate.id, { type: 'text', value: 'XYZ-999' }]])
    held.value = { [plate.id]: { type: 'text', value: 'QQQ-111' } }
    await nextTick()
    expect([record.values[plate.id], record.changes.value]).toEqual([{ type: 'text', value: 'QQQ-111' }, []])
    record.state(plate.id).clear()
    record.reset()
    expect(record.values[plate.id]).toEqual({ type: 'text', value: 'QQQ-111' })
  })
})
