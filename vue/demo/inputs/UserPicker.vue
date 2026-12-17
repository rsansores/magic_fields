<script setup lang="ts">
// A reference to a user as a select; several as checkboxes, each user once.
import { users } from '../trucks.js'
import { fieldProps } from './props.js'

defineProps(fieldProps)
</script>

<template>
  <span v-if="field.type === 'multi_reference'" class="choices">
    <label v-for="u in users" :key="u.id">
      <input
        type="checkbox"
        :name="field.key"
        :checked="state.chosen.value.includes(u.id)"
        :disabled="disabled"
        @change="state.toggle(u.id)"
      />
      {{ u.name }}
    </label>
  </span>
  <select
    v-else
    :value="state.chosen.value[0] ?? ''"
    :disabled="disabled"
    @change="
      (e) => {
        const id = (e.target as HTMLSelectElement).value
        if (id) state.toggle(id, true)
        else state.clear()
      }
    "
  >
    <option value="">—</option>
    <option v-for="u in users" :key="u.id" :value="u.id">{{ u.name }}</option>
  </select>
</template>
