<script setup lang="ts">
// The dispatcher: draws `field` with the component the host registered for
// its type and mode (`registerFieldComponents`), handing it the field, its
// state, its value and the host's labels (`FieldComponentProps`). No markup of its own; a type with no component draws
// the `missing` slot, or nothing.
import { computed, inject } from 'vue'
import type { Field, FieldValue } from '../core/contract/types.js'
import type { Messages } from '../core/messages.js'
import type { Labels, Say } from '../core/values.js'
import { FIELD_COMPONENTS, type FieldMode } from './registry.js'
import { useField } from './useField.js'

const props = withDefaults(
  defineProps<{
    field: Field
    /** Where it is drawn: `edit` (a form), `read` (a record's page), `cell` (a listing). */
    mode?: FieldMode
    /** What the record holds now. */
    held?: FieldValue | null
    /** The value a person starts from when there is none. */
    default?: FieldValue | null
    disabled?: boolean
    labels?: Labels
    locale?: string
    timeZone?: string
    messages?: Messages
    /** The host's formats for a date, a moment and a number (`Say`). */
    say?: Say
  }>(),
  {
    mode: 'edit',
    held: null,
    default: null,
    labels: undefined,
    locale: undefined,
    timeZone: undefined,
    messages: undefined,
    say: undefined,
  },
)

const model = defineModel<FieldValue | null>({ default: null })

defineSlots<{
  /** Drawn when the host registered no component for the field's type and mode. */
  missing?(props: { field: Field; mode: FieldMode }): unknown
}>()

const components = inject(FIELD_COMPONENTS, {})
const component = computed(() => components[props.field.type]?.[props.mode] ?? null)
const state = useField(() => props.field, model, {
  held: () => props.held,
  default: () => props.default,
  get labels() {
    return props.labels
  },
  get locale() {
    return props.locale
  },
  get timeZone() {
    return props.timeZone
  },
  get messages() {
    return props.messages
  },
  get say() {
    return props.say
  },
})
</script>

<template>
  <component
    :is="component"
    v-if="component"
    :field="field"
    :mode="mode"
    :state="state"
    :model-value="model"
    :disabled="disabled"
    :labels="labels"
    @update:model-value="model = $event"
  />
  <slot v-else name="missing" :field="field" :mode="mode" />
</template>
