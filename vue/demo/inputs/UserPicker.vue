<script setup lang="ts">
// A reference to a user as a select; several as checkboxes, each user once.
import type { FieldReference, FieldValue } from '../../src/index.js'
import { users } from '../trucks.js'
import { fieldProps } from './props.js'

const props = defineProps(fieldProps)
const emit = defineEmits<{ 'update:modelValue': [FieldValue | null] }>()
const kind = () =>
  props.field.type === 'reference' || props.field.type === 'multi_reference' ? props.field.kind : ''
const held = (): FieldReference[] =>
  props.modelValue?.type === 'multi_reference' ? props.modelValue.value : []
const toggle = (id: string, on: boolean) => {
  const rest = held().filter((r) => r.id !== id)
  const next = on ? [...rest, { kind: kind(), id }] : rest
  emit('update:modelValue', next.length ? { type: 'multi_reference', value: next } : null)
}
</script>

<template>
  <span v-if="field.type === 'multi_reference'" class="choices">
    <label v-for="u in users" :key="u.id">
      <input
        type="checkbox"
        :name="field.key"
        :checked="held().some((r) => r.id === u.id)"
        :disabled="disabled"
        @change="(e) => toggle(u.id, (e.target as HTMLInputElement).checked)"
      />
      {{ u.name }}
    </label>
  </span>
  <select
    v-else
    :value="modelValue?.type === 'reference' ? modelValue.value.id : ''"
    :disabled="disabled"
    @change="
      (e) => {
        const id = (e.target as HTMLSelectElement).value
        emit('update:modelValue', id ? { type: 'reference', value: { kind: kind(), id } } : null)
      }
    "
  >
    <option value="">—</option>
    <option v-for="u in users" :key="u.id" :value="u.id">{{ u.name }}</option>
  </select>
</template>
