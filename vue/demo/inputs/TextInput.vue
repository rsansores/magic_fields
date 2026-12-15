<script setup lang="ts">
// Every type a person types: a text input of the browser's kind for it,
// read with `fromText`; what reads as no value of the type says so.
import { computed, ref, watch } from 'vue'
import {
  fromText,
  momentFromLocal,
  momentToLocal,
  toText,
  type FieldValue,
  type TextType,
} from '../../src/index.js'
import { fieldProps } from './props.js'

const props = defineProps(fieldProps)
const emit = defineEmits<{ 'update:modelValue': [FieldValue | null] }>()

const type = computed(() => props.field.type as TextType)
const kind = computed(
  () =>
    ({
      integer: 'number',
      decimal: 'text',
      date: 'date',
      datetime: 'datetime-local',
      email: 'email',
      phone: 'tel',
    })[type.value as string] ?? 'text',
)
const shown = (v: FieldValue | null) => (v?.type === 'datetime' ? momentToLocal(v.value) : toText(v))
const text = ref(shown(props.modelValue))
const unreadable = ref(false)
watch(
  () => props.modelValue,
  (v) => {
    if (!unreadable.value) text.value = shown(v)
  },
)

function input(e: Event) {
  text.value = (e.target as HTMLInputElement).value
  const raw =
    type.value === 'datetime' ? (momentFromLocal(text.value) ?? (text.value ? '?' : '')) : text.value
  const value = fromText(type.value, raw)
  unreadable.value = value === undefined
  if (value !== undefined) emit('update:modelValue', value)
}
</script>

<template>
  <input
    :type="kind"
    :value="text"
    :disabled="disabled"
    :inputmode="field.type === 'decimal' ? 'decimal' : undefined"
    :aria-invalid="unreadable || !!state.refusal.value"
    @input="input"
  />
  <small v-if="unreadable" class="problem">Expected: {{ field.type }}.</small>
</template>
