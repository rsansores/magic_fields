import {
  computed,
  reactive,
  ref,
  shallowRef,
  toValue,
  watch,
  type ComputedRef,
  type MaybeRefOrGetter,
  type Ref,
} from 'vue'
import type { Field, FieldRefusal, FieldValue } from '../core/contract/types.js'
import { validate } from '../core/validate.js'
import { changes, sameValue } from '../core/values.js'
import { useField, type FieldState } from './useField.js'
import type { SayOptions } from '../core/values.js'

/** Values by field id. */
export type RecordValues = Record<string, FieldValue | null | undefined>

/** What `useRecordFields` is given. */
export interface RecordFieldsOptions extends SayOptions {
  /** What the record holds now, by field id: nothing for a record being created, or one still being read. */
  held?: MaybeRefOrGetter<RecordValues | undefined>
  /** The defaults, by field id: what a record being created starts from. */
  defaults?: MaybeRefOrGetter<RecordValues | undefined>
  /**
   * Whether the record is being created. Left out, a record that holds
   * nothing (`held` is `undefined`) is: say it when `held` is also
   * `undefined` while an existing record is still being read.
   */
  creating?: MaybeRefOrGetter<boolean | undefined>
  /**
   * What a change of what the record holds does to the values. `false`
   * (the default): the form starts again. `true`: a field a person changed
   * keeps what they entered — a refetch landing mid-edit discards nothing —
   * and every other field follows what the record holds; a record being
   * created starts each field on its default once, so one a person cleared
   * stays cleared.
   */
  keepTouched?: boolean
  /**
   * Which fields are refused. `'all'` (the default): every field, as a
   * write of the whole record is. `'moved'`: a field whose value moved from
   * what the record holds, and a required one of a record being created —
   * as a write of only what changed (`changes`) is: a required field a
   * record never held is no refusal until it is written.
   */
  refuse?: 'all' | 'moved'
}

/** A record's custom fields, as a form edits them. */
export interface RecordFields {
  /** The values being edited, by field id. */
  values: Record<string, FieldValue | null>
  /**
   * What the values are measured against, by field id: what the record
   * holds — as last read, or as last saved (`markPristine`).
   */
  stored: ComputedRef<Readonly<Record<string, FieldValue | null>>>
  /** The state of the field `id`, for its input. */
  state(id: string): FieldState
  /** Why the crate would refuse the values, field by field, in the fields' order. */
  refusals: ComputedRef<FieldRefusal[]>
  /** The same refusals, by field id. */
  refused: ComputedRef<Record<string, FieldRefusal>>
  /** Whether it would refuse none. */
  valid: ComputedRef<boolean>
  /** The writes that take the record from what it holds to the values: what the crate's `Values::write` takes. */
  changes: ComputedRef<Array<[string, FieldValue | null]>>
  /**
   * Whether every refusal is to be shown, not only those of the fields a
   * person changed: a save was tried (`reveal`). Saving (`markPristine`) or
   * starting again (`reseed`) hides them again.
   */
  revealed: Readonly<Ref<boolean>>
  /** Shows every refusal: a save was tried with some. */
  reveal(): void
  /** Back to what the record holds — or, being created, to the defaults. */
  reset(): void
  /** The values, taken as what the record holds: the form around them saved them. */
  markPristine(): void
  /**
   * What the record holds, shown again over what was entered — someone
   * else saved it first, and the form edits from what won.
   */
  reseed(): void
}

/**
 * The custom fields of one record in a form: its values, started from
 * what it holds (or from the defaults when it holds nothing — a record
 * being created), each field's state for its input, the refusals, and the
 * writes the form sends. Every value comes in (`held`, `defaults`): the
 * host reads them as it reads anything else, and the form keeps nothing
 * but what is being edited.
 */
export function useRecordFields(
  fields: MaybeRefOrGetter<readonly Field[]>,
  options: RecordFieldsOptions = {},
): RecordFields {
  const list = computed(() => toValue(fields))
  const creating = () => toValue(options.creating) ?? toValue(options.held) == null
  const defaults = () => toValue(options.defaults) ?? {}
  const values = reactive<Record<string, FieldValue | null>>({})
  const stored = shallowRef<Record<string, FieldValue | null>>({})
  const revealed = ref(false)
  const states = new Map<string, FieldState>()

  const reset = () => {
    const from = creating() ? defaults() : stored.value
    for (const id of Object.keys(values)) delete values[id]
    for (const f of list.value) values[f.id] = from[f.id] ?? null
  }
  const storedOf = (fields: readonly Field[], held: RecordValues | undefined) =>
    Object.fromEntries(fields.map((f) => [f.id, held?.[f.id] ?? null]))

  if (options.keepTouched) {
    watch(
      () => [list.value, toValue(options.held)] as const,
      ([fields, held]) => {
        const before = stored.value
        const seen = storedOf(fields, held)
        for (const f of fields) {
          const touched = f.id in before && !sameValue(values[f.id], before[f.id])
          const suggested = creating() && !(f.id in before) ? (defaults()[f.id] ?? null) : null
          values[f.id] = touched ? (values[f.id] ?? null) : (seen[f.id] ?? suggested)
        }
        stored.value = seen
      },
      { immediate: true },
    )
  } else {
    watch(
      [() => toValue(options.held), list],
      ([held, fields]) => {
        stored.value = storedOf(fields, held)
        reset()
      },
      { immediate: true },
    )
  }

  const moved = computed(() => changes(list.value, values, stored.value))
  /** Each field refused, with why, in the fields' order. */
  const refusing = computed((): Array<[string, FieldRefusal]> => {
    const ids = new Set(moved.value.map(([id]) => id))
    const fresh = creating()
    const judged = (f: Field) => options.refuse !== 'moved' || ids.has(f.id) || (fresh && f.required === true)
    return list.value.flatMap((f): Array<[string, FieldRefusal]> => {
      const refusal = judged(f) ? validate(f, values[f.id], stored.value[f.id]) : null
      return refusal ? [[f.id, refusal]] : []
    })
  })
  const refusals = computed(() => refusing.value.map(([, refusal]) => refusal))
  const refused = computed((): Record<string, FieldRefusal> => Object.fromEntries(refusing.value))

  return {
    values,
    stored: computed(() => stored.value),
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
          held: () => stored.value[id],
          default: () => toValue(options.defaults)?.[id],
          refusal: () => refused.value[id] ?? null,
        })
        states.set(id, state)
      }
      return state
    },
    refusals,
    refused,
    valid: computed(() => refusals.value.length === 0),
    changes: moved,
    revealed,
    reveal: () => {
      revealed.value = true
    },
    reset,
    markPristine() {
      stored.value = { ...values }
      revealed.value = false
    },
    reseed() {
      for (const f of list.value) values[f.id] = stored.value[f.id] ?? null
      revealed.value = false
    },
  }
}
