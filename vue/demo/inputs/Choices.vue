<script setup lang="ts">
// A choice as radio buttons, a multiple choice as checkboxes: the options
// the state offers — an archived one only to the record that holds it.
import { fieldProps } from './props.js'

const props = defineProps(fieldProps)
const label = (id: string) => props.labels?.option?.(props.field, id) ?? id
</script>

<template>
  <span class="choices">
    <label v-for="o in state.offered.value" :key="o.id">
      <input
        :type="field.type === 'choice' ? 'radio' : 'checkbox'"
        :name="field.key"
        :checked="state.chosen.value.includes(o.id)"
        :disabled="disabled"
        @change="state.toggle(o.id)"
      />
      {{ label(o.id) }}<em v-if="o.archived"> (archived)</em>
    </label>
    <button v-if="field.type === 'choice' && !state.empty.value" type="button" @click="state.clear()">
      none
    </button>
  </span>
</template>
