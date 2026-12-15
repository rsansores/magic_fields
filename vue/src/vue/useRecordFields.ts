import { computed, reactive, toValue, watch, type ComputedRef, type MaybeRefOrGetter } from 'vue'
import type { Field, FieldRefusal, FieldValue } from '../core/contract/types.js'
import { validateRecord } from '../core/validate.js'
import { changes } from '../core/values.js'
import { useField, type FieldState } from './useField.js'
import type { SayOptions } from '../core/values.js'

/** Values by field id. */
export type RecordValues = Record<string, FieldValue | null | undefined>

/** What `useRecordFields` is given. */
export interface RecordFieldsOptions extends SayOptions {
  /** What the record holds now, by field id: nothing for a record being created. */
  held?: MaybeRefOrGetter<RecordValues | undefined>
  /** The defaults, by field id: what a record being created starts from. */
  defaults?: MaybeRefOrGetter<RecordValues | undefined>
}

/** A record's custom fields, as a form edits them. */
export interface RecordFields {
  /** The values being edited, by field id. */
  values: Record<string, FieldValue | null>
  /** The state of the field `id`, for its input. */
  state(id: string): FieldState
  /** Why the crate would refuse the values, field by field, in the fields' order. */
  refusals: ComputedRef<FieldRefusal[]>
  /** Whether it would refuse none. */
  valid: ComputedRef<boolean>
  /** The writes that take the record from what it holds to the values: what the crate's `Values::write` takes. */
  changes: ComputedRef<Array<[string, FieldValue | null]>>
  /** Back to what the record holds — or, being created, to the defaults. */
  reset(): void
}

/**
 * The custom fields of one record in a form: its values, started from
 * what it holds (or from the defaults when it holds nothing — a record
 * being created), each field's state for its input, and the writes the
 * form sends. A change of what the record holds starts the form again.
 */
export function useRecordFields(
  fields: MaybeRefOrGetter<readonly Field[]>,
  options: RecordFieldsOptions = {},
): RecordFields {
  const list = computed(() => toValue(fields))
  const held = computed(() => toValue(options.held) ?? {})
  const creating = computed(() => toValue(options.held) == null)
  const values = reactive<Record<string, FieldValue | null>>({})
  const states = new Map<string, FieldState>()

  const reset = () => {
    const from = creating.value ? (toValue(options.defaults) ?? {}) : held.value
    for (const id of Object.keys(values)) delete values[id]
    for (const f of list.value) values[f.id] = from[f.id] ?? null
  }
  reset()
  watch([held, list], reset)

  return {
    values,
    state(id) {
      let state = states.get(id)
      if (!state) {
        const field = computed(() => {
          const f = list.value.find((f) => f.id === id)
          if (!f) throw new Error(`no field ${id}`)
          return f
        })
        const value = computed<FieldValue | null>({
          get: () => values[id] ?? null,
          set: (v) => {
            values[id] = v
          },
        })
        state = useField(field, value, {
          ...options,
          held: () => held.value[id],
          default: () => toValue(options.defaults)?.[id],
        })
        states.set(id, state)
      }
      return state
    },
    refusals: computed(() => validateRecord(list.value, values, held.value)),
    valid: computed(() => validateRecord(list.value, values, held.value).length === 0),
    changes: computed(() => changes(list.value, values, held.value)),
    reset,
  }
}
