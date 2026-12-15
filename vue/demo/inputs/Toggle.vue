<script setup lang="ts">
import type { FieldValue } from '../../src/index.js'
import { fieldProps } from './props.js'

defineProps(fieldProps)
const emit = defineEmits<{ 'update:modelValue': [FieldValue | null] }>()
</script>

<template>
  <select
    :value="modelValue?.type === 'boolean' ? String(modelValue.value) : ''"
    :disabled="disabled"
    @change="
      (e) => {
        const v = (e.target as HTMLSelectElement).value
        emit('update:modelValue', v === '' ? null : { type: 'boolean', value: v === 'true' })
      }
    "
  >
    <option value="">—</option>
    <option value="true">Yes</option>
    <option value="false">No</option>
  </select>
</template>
