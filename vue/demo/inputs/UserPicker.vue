<script setup lang="ts">
import type { FieldValue } from '../../src/index.js'
import { users } from '../trucks.js'
import { fieldProps } from './props.js'

const props = defineProps(fieldProps)
const emit = defineEmits<{ 'update:modelValue': [FieldValue | null] }>()
const kind = () => (props.field.type === 'reference' ? props.field.kind : '')
</script>

<template>
  <select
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
