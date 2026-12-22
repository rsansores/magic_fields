import { effectScope, nextTick, ref } from 'vue'
import { describe, expect, it } from 'vitest'
import type { Field, FieldValue } from '../core/contract/types.js'
import { useRecordFields, type RecordValues } from './useRecordFields.js'

// A form that saves only what moved, over a record its host reads and reads
// again: the fields of a record of equipment.
const notes: Field = { id: 'notes', key: 'notes', type: 'text', max_length: 5 }
const count: Field = { id: 'count', key: 'count', type: 'integer', required: true }
const zone: Field = {
  id: 'zone',
  key: 'zone',
  type: 'choice',
  required: true,
  options: [{ id: 'o1' }, { id: 'o2' }],
}
const price: Field = { id: 'price', key: 'price', type: 'decimal', required: true }
const evidence: Field = { id: 'evidence', key: 'evidence', type: 'multi_reference', kind: 'file', max: 3 }
const defaults: RecordValues = {
  zone: { type: 'choice', value: 'o1' },
  price: { type: 'decimal', value: '12.50' },
}

/** The form over `fields` as a host wires it: kept through a refetch, refusing what moved. */
function formOf(fields: Field[], held: RecordValues | undefined, creating = false) {
  const stored = ref(held)
  const form = effectScope().run(() =>
    useRecordFields(fields, {
      held: () => stored.value,
      defaults,
      creating,
      keepTouched: true,
      refuse: 'moved',
    }),
  )!
  return { form, stored }
}

describe('a form kept through a refetch', () => {
  it('sends only what moved', () => {
    const { form } = formOf([zone, notes], { zone: { type: 'choice', value: 'o1' } })
    expect(form.changes.value).toEqual([])
    form.values.zone = { type: 'choice', value: 'o2' }
    expect(form.changes.value).toEqual([['zone', { type: 'choice', value: 'o2' }]])
  })

  it('refuses what moved, by field and in the fields’ order', () => {
    const { form } = formOf([notes, count], { count: { type: 'integer', value: 3 } })
    form.values.notes = { type: 'text', value: 'more than five' }
    form.values.count = null
    expect(form.refusals.value.map((r) => r.rule)).toEqual(['too_long', 'required'])
    expect(Object.keys(form.refused.value)).toEqual(['notes', 'count'])
    expect(form.refused.value.notes).toMatchObject({ field: 'notes', rule: 'too_long', max: 5 })
    expect(form.valid.value).toBe(false)
  })

  it('refuses a required field a new record leaves empty, and a value of another type', () => {
    const { form } = formOf([count, notes], undefined, true)
    expect(form.refusals.value.map((r) => r.rule)).toEqual(['required'])
    form.values.count = { type: 'decimal', value: '1.5' }
    expect(form.refusals.value.map((r) => r.rule)).toEqual(['wrong_type'])
  })

  it('does not refuse a required field a stored record never held: only what moves is written', () => {
    const { form } = formOf([count], {})
    expect([form.refusals.value, form.valid.value]).toEqual([[], true])
  })

  it('tells each field’s input what the record refuses, and nothing more', () => {
    const { form } = formOf([count, notes], { notes: { type: 'text', value: 'longer than five' } })
    expect([form.state('count').refusal.value, form.state('count').refusalText.value]).toEqual([null, null])
    expect(form.state('notes').refusal.value).toBeNull()
    form.values.count = { type: 'decimal', value: '1.5' }
    expect(form.state('count').refusal.value).toEqual(form.refused.value.count)
    expect(form.state('count').refusalText.value).not.toBeNull()
  })

  it('starts a new record on its defaults, once', async () => {
    const { form, stored } = formOf([zone, price, notes], undefined, true)
    expect(form.values).toEqual({
      zone: { type: 'choice', value: 'o1' },
      price: { type: 'decimal', value: '12.50' },
      notes: null,
    })
    form.values.zone = null
    stored.value = {}
    await nextTick()
    expect(form.values.zone).toBeNull()
    expect(form.values.price).toEqual({ type: 'decimal', value: '12.50' })
  })

  it('keeps an edit through a refetch, and follows the rest', async () => {
    const { form, stored } = formOf([notes, count], {
      notes: { type: 'text', value: 'a' },
      count: { type: 'integer', value: 1 },
    })
    form.values.notes = { type: 'text', value: 'b' }
    stored.value = { notes: { type: 'text', value: 'a' }, count: { type: 'integer', value: 2 } }
    await nextTick()
    expect(form.values).toEqual({
      notes: { type: 'text', value: 'b' },
      count: { type: 'integer', value: 2 },
    })
    expect(form.stored.value).toEqual(stored.value)
  })

  it('reads what an existing record holds once it is read', async () => {
    const { form, stored } = formOf([notes], undefined)
    expect([form.values.notes, form.refusals.value]).toEqual([null, []])
    stored.value = { notes: { type: 'text', value: 'a' } }
    await nextTick()
    expect([form.values.notes, form.changes.value]).toEqual([{ type: 'text', value: 'a' }, []])
  })

  it('shows what won over what was entered once someone else saved first', async () => {
    const { form, stored } = formOf([notes, count], {
      notes: { type: 'text', value: 'a' },
      count: { type: 'integer', value: 1 },
    })
    form.values.notes = { type: 'text', value: 'b' }
    form.reveal()
    expect(form.revealed.value).toBe(true)
    stored.value = { notes: { type: 'text', value: 'c' }, count: { type: 'integer', value: 2 } }
    await nextTick()
    form.reseed()
    expect(form.values).toEqual({
      notes: { type: 'text', value: 'c' },
      count: { type: 'integer', value: 2 },
    })
    expect([form.changes.value, form.revealed.value]).toEqual([[], false])
  })

  it('takes what is entered as stored once the form saved it', () => {
    const { form } = formOf([notes], {})
    form.values.notes = { type: 'text', value: 'x' }
    form.reveal()
    form.markPristine()
    expect([form.changes.value, form.revealed.value]).toEqual([[], false])
    expect(form.stored.value.notes).toEqual({ type: 'text', value: 'x' })
    expect(form.state('notes').changed.value).toBe(false)
  })

  it('keeps a failed save to send again', async () => {
    const held: FieldValue = { type: 'multi_reference', value: [{ kind: 'file', id: 's1' }] }
    const { form, stored } = formOf([evidence], { evidence: held })
    const drawn: FieldValue = { type: 'multi_reference', value: [{ kind: 'file', id: 'new' }] }
    form.values.evidence = drawn
    // A save that timed out marks nothing stored, and the record read again
    // still holds the old one: retried, the form sends the same.
    stored.value = { evidence: { ...held } }
    await nextTick()
    expect(form.changes.value).toEqual([['evidence', drawn]])
  })

  it('refuses past a maximum before sending', () => {
    const { form } = formOf([evidence], {})
    form.values.evidence = {
      type: 'multi_reference',
      value: ['a', 'b', 'c', 'd'].map((id) => ({ kind: 'file', id })),
    }
    expect(form.refused.value.evidence).toMatchObject({ rule: 'too_many_references', max: 3 })
  })
})

describe('a form that starts again', () => {
  it('refuses every field, and markPristine and reseed hold until what the record holds changes', async () => {
    const held = ref<RecordValues | undefined>({ notes: { type: 'text', value: 'a' } })
    const form = effectScope().run(() => useRecordFields([notes, count], { held }))!
    expect(form.refusals.value.map((r) => r.rule)).toEqual(['required'])
    expect(form.refused.value).toEqual({ count: { field: 'count', rule: 'required' } })
    form.values.notes = { type: 'text', value: 'b' }
    form.markPristine()
    expect(form.changes.value).toEqual([])
    form.values.notes = { type: 'text', value: 'c' }
    form.reseed()
    expect(form.values.notes).toEqual({ type: 'text', value: 'b' })
    held.value = { notes: { type: 'text', value: 'd' } }
    await nextTick()
    expect([form.values.notes, form.stored.value.notes]).toEqual([
      { type: 'text', value: 'd' },
      { type: 'text', value: 'd' },
    ])
  })

  it('is created when told so, though it holds nothing yet', () => {
    const form = effectScope().run(() =>
      useRecordFields([zone], { held: undefined, defaults, creating: false }),
    )!
    expect(form.values.zone).toBeNull()
  })
})
