<script setup lang="ts">
// A value read, on a record's page or in a cell: what the state says of it.
import { fieldProps } from './props.js'

defineProps(fieldProps)
</script>

<template>
  <span :data-mode="mode" :data-empty="state.empty.value || undefined">{{
    state.cellText.value || '—'
  }}</span>
</template>
