import { computed, toValue, type ComputedRef, type MaybeRefOrGetter, type Ref } from 'vue'
import type { Field, FieldChoice, FieldRefusal, FieldValue } from '../core/contract/types.js'
import { validate } from '../core/validate.js'
import { cellText, refusalText, sameValue, type SayOptions } from '../core/values.js'

/** What `useField` is given. */
export interface FieldOptions extends SayOptions {
  /** The value the record holds now: an archived option it holds stays offered. */
  held?: MaybeRefOrGetter<FieldValue | null | undefined>
  /** The value a person starts from when there is none: the definition's default, the host's. */
  default?: MaybeRefOrGetter<FieldValue | null | undefined>
  /**
   * Why the value is refused, when something else judges it — the record
   * the field belongs to. Left out, the field judges its value itself.
   */
  refusal?: MaybeRefOrGetter<FieldRefusal | null>
}

/** A field's state, as its input reads and writes it. */
export interface FieldState {
  field: ComputedRef<Field>
  /** The value, `null` for none. */
  value: Ref<FieldValue | null>
  /** Whether it holds no value. */
  empty: ComputedRef<boolean>
  /** Why the crate would refuse it, or `null`. */
  refusal: ComputedRef<FieldRefusal | null>
  /** That, in words. */
  refusalText: ComputedRef<string | null>
  /** Whether it differs from what the record holds. */
  changed: ComputedRef<boolean>
  /** Whether it is the default. */
  isDefault: ComputedRef<boolean>
  /** What a cell of a listing says of it. */
  cellText: ComputedRef<string>
  /** The options a person may choose: the field's offered ones, and an archived one the record holds. */
  offered: ComputedRef<FieldChoice[]>
  /**
   * The ids chosen: of the options, for a choice or a multiple choice; of
   * the rows, for a reference or several references.
   */
  chosen: ComputedRef<string[]>
  /** Sets the value; `null` clears it. */
  set(value: FieldValue | null): void
  /** Clears it. */
  clear(): void
  /** Sets it to the default, or none when there is none. */
  reset(): void
  /**
   * Chooses `id` — the option of a choice, one more of a multiple choice,
   * the row of a reference (of the field's kind), one more of several
   * references — or unchooses it. A list left empty is no value.
   */
  toggle(id: string, on?: boolean): void
}

/**
 * The state of `field`'s value in `value`: whether it is empty, why the
 * crate would refuse it, what a cell says of it, and the options a
 * person may choose — what the input the host registered for its type
 * reads and writes.
 */
export function useField(
  field: MaybeRefOrGetter<Field>,
  value: Ref<FieldValue | null>,
  options: FieldOptions = {},
): FieldState {
  const f = computed(() => toValue(field))
  const held = computed(() => toValue(options.held) ?? null)
  const fallback = computed(() => toValue(options.default) ?? null)
  const judged = options.refusal
  const refusal = computed(() =>
    judged === undefined ? validate(f.value, value.value, held.value) : (toValue(judged) ?? null),
  )
  const chosen = computed((): string[] => {
    const v = value.value
    switch (v?.type) {
      case 'choice':
        return [v.value]
      case 'multi_choice':
        return v.value
      case 'reference':
        return [v.value.id]
      case 'multi_reference':
        return v.value.map((r) => r.id)
      default:
        return []
    }
  })
  const set = (v: FieldValue | null) => {
    value.value = v
  }
  return {
    field: f,
    value,
    empty: computed(() => value.value == null),
    refusal,
    refusalText: computed(() => (refusal.value ? refusalText(refusal.value, f.value, options) : null)),
    changed: computed(() => !sameValue(value.value, held.value)),
    isDefault: computed(() => sameValue(value.value, fallback.value)),
    cellText: computed(() => cellText(f.value, value.value, options)),
    offered: computed(() => {
      const fd = f.value
      if (fd.type !== 'choice' && fd.type !== 'multi_choice') return []
      const h = held.value
      const kept = (id: string) =>
        (h?.type === 'choice' && h.value === id) || (h?.type === 'multi_choice' && h.value.includes(id))
      return fd.options.filter((o) => !o.archived || kept(o.id))
    }),
    chosen,
    set,
    clear: () => set(null),
    reset: () => set(fallback.value),
    toggle(id, on) {
      const fd = f.value
      const now = chosen.value.includes(id)
      const want = on ?? !now
      if (want === now) return
      const ids = want ? [...chosen.value, id] : chosen.value.filter((c) => c !== id)
      if (fd.type === 'choice') set(want ? { type: 'choice', value: id } : null)
      if (fd.type === 'multi_choice') set(ids.length ? { type: 'multi_choice', value: ids } : null)
      if (fd.type === 'reference') set(want ? { type: 'reference', value: { kind: fd.kind, id } } : null)
      if (fd.type === 'multi_reference') {
        const references = ids.map((row) => ({ kind: fd.kind, id: row }))
        set(references.length ? { type: 'multi_reference', value: references } : null)
      }
    },
  }
}
