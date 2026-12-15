import type { PropType } from 'vue'
import type { Field, FieldMode, FieldState, FieldValue, Labels } from '../../src/index.js'

/** The props the dispatcher gives every input of the demo (`FieldComponentProps`). */
export const fieldProps = {
  field: { type: Object as PropType<Field>, required: true },
  mode: { type: String as PropType<FieldMode>, required: true },
  state: { type: Object as PropType<FieldState>, required: true },
  modelValue: { type: Object as PropType<FieldValue | null>, default: null },
  disabled: Boolean,
  labels: { type: Object as PropType<Labels>, default: undefined },
} as const
