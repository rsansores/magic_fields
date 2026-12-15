// magic_fields_vue: the custom fields of magic_fields, for Vue 3, headless.
//
// What a form, a record's page and a listing need of a custom field — its
// state, the crate's checks, what a cell says — and a dispatcher that draws
// each type with the component the host's design system registers for it.
// The package draws nothing a person sees but an unstyled signature pad.

export { default as DynamicField } from './vue/DynamicField.vue'
export { default as SignaturePad } from './vue/SignaturePad.vue'

export { useField } from './vue/useField.js'
export type { FieldState, FieldOptions } from './vue/useField.js'
export { useRecordFields } from './vue/useRecordFields.js'
export type { RecordFields, RecordFieldsOptions, RecordValues } from './vue/useRecordFields.js'
export { useFieldEditor } from './vue/useFieldEditor.js'
export type { FieldEditor } from './vue/useFieldEditor.js'
export { useSignaturePad } from './vue/useSignaturePad.js'
export type { SignaturePad as SignaturePadState, Paper, PenEvent } from './vue/useSignaturePad.js'
export {
  registerFieldComponents,
  provideFieldComponents,
  missingComponents,
  FIELD_COMPONENTS,
  FIELD_MODES,
} from './vue/registry.js'
export type { FieldMode, FieldComponents, MissingComponent, FieldComponentProps } from './vue/registry.js'

// Everything framework-free, also as `magic_fields_vue/core`.
export * from './core/index.js'
