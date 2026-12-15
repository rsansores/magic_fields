import { inject, provide, type App, type Component, type InjectionKey } from 'vue'
import type { FieldType } from '../core/contract/types.js'
import { FIELD_TYPES } from '../core/editor.js'

/** Where a field is drawn: in a form, read on a record's page, or in a listing's cell. */
export type FieldMode = 'edit' | 'read' | 'cell'

/** Every mode, in the order `missingComponents` reports them. */
export const FIELD_MODES: readonly FieldMode[] = ['edit', 'read', 'cell']

/**
 * The host's components, by type and mode. A component is given the
 * props of `FieldComponentProps`; one registered for a type as `edit`
 * only is drawn in that mode only.
 */
export type FieldComponents = Partial<Record<FieldType, Partial<Record<FieldMode, Component>>>>

/** A type and a mode with no component. */
export interface MissingComponent {
  type: FieldType
  mode: FieldMode
}

/** Where the components are provided. */
export const FIELD_COMPONENTS: InjectionKey<FieldComponents> = Symbol('magic_fields components')

/** The types and modes, of `modes`, with no component in `components`. */
export function missingComponents(
  components: FieldComponents,
  modes: readonly FieldMode[] = FIELD_MODES,
): MissingComponent[] {
  return FIELD_TYPES.flatMap((type) =>
    modes.filter((mode) => !components[type]?.[mode]).map((mode) => ({ type, mode })),
  )
}

/**
 * Registers the host's components for the whole application, at start-up,
 * and reports the types and modes that have none — which the dispatcher
 * draws as its `missing` slot, or not at all.
 *
 * ```ts
 * const missing = registerFieldComponents(app, { text: { edit: TextField, read: Plain, cell: Plain } })
 * if (missing.length) console.warn('custom fields with no component', missing)
 * ```
 */
export function registerFieldComponents(
  app: App,
  components: FieldComponents,
  modes: readonly FieldMode[] = FIELD_MODES,
): MissingComponent[] {
  app.provide(FIELD_COMPONENTS, components)
  return missingComponents(components, modes)
}

/**
 * Provides `components` to the component calling it and those under it,
 * over the application's, mode by mode: a type's modes not given here keep
 * the application's component.
 */
export function provideFieldComponents(components: FieldComponents): void {
  const outer = inject(FIELD_COMPONENTS, {})
  const merged: FieldComponents = { ...outer }
  for (const type of Object.keys(components) as FieldType[])
    merged[type] = { ...outer[type], ...components[type] }
  provide(FIELD_COMPONENTS, merged)
}

/** The props the dispatcher gives a registered component. */
export interface FieldComponentProps {
  field: import('../core/contract/types.js').Field
  mode: FieldMode
  state: import('./useField.js').FieldState
  modelValue: import('../core/contract/types.js').FieldValue | null
  disabled?: boolean
  /** The host's labels of options and referenced rows. */
  labels?: import('../core/values.js').Labels
}
