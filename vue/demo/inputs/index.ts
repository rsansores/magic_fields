import type { Component } from 'vue'
import { FIELD_TYPES, TEXT_TYPES, type FieldComponents } from '../../src/index.js'
import Choices from './Choices.vue'
import Plain from './Plain.vue'
import TextInput from './TextInput.vue'
import Toggle from './Toggle.vue'
import UserPicker from './UserPicker.vue'

const edit = (type: string): Component =>
  (TEXT_TYPES as readonly string[]).includes(type)
    ? TextInput
    : type === 'boolean'
      ? Toggle
      : type === 'reference' || type === 'multi_reference'
        ? UserPicker
        : Choices

/** The demo's own plain components, one per type and mode, as a host's design system would register them. */
export const components: FieldComponents = Object.fromEntries(
  FIELD_TYPES.map((type) => [type, { edit: edit(type), read: Plain, cell: Plain }]),
)
