import { computed, type ComputedRef, type Ref } from 'vue'
import type { Field, FieldType, FieldValue } from '../core/contract/types.js'
import {
  addOption,
  archiveOption,
  changeType,
  defaultField,
  definitionProblems,
  moveOption,
  settingsOf,
  validateDefault,
  withRequired,
  withSetting,
  type DefinitionProblem,
  type Setting,
} from '../core/editor.js'
import { problemText, type Messages } from '../core/messages.js'

/** An editor of one definition, over the field it edits. */
export interface FieldEditor {
  /** The settings of the field's type, in order. */
  settings: ComputedRef<Setting[]>
  /** What the definition lacks or contradicts. */
  problems: ComputedRef<DefinitionProblem[]>
  /** The problems of one setting, in words. */
  problemsOf(setting: DefinitionProblem['setting']): string[]
  /** The field a default is entered as: drawn with the type's own `edit` component. */
  defaultField: ComputedRef<Field>
  /** Why the crate would refuse `value` as the default, in a new record, or `null`. */
  defaultRefusal(value: FieldValue | null): ReturnType<typeof validateDefault>
  setType(type: FieldType): void
  setRequired(required: boolean): void
  set(name: Setting['name'], value: unknown): void
  addOption(id: string): void
  archiveOption(id: string, archived?: boolean): void
  moveOption(id: string, index: number): void
}

/**
 * The logic of an editor of `field`'s definition: the settings to draw for
 * its type, each change written back to `field`, what it lacks, and the
 * field its default is entered as. The host draws each setting, and keeps
 * the labels of the field and its options.
 */
export function useFieldEditor(field: Ref<Field>, messages?: Messages): FieldEditor {
  const problems = computed(() => definitionProblems(field.value))
  const write = (next: Field) => {
    field.value = next
  }
  return {
    settings: computed(() => settingsOf(field.value.type)),
    problems,
    problemsOf: (setting) =>
      problems.value.filter((p) => p.setting === setting).map((p) => problemText(p, messages)),
    defaultField: computed(() => defaultField(field.value)),
    defaultRefusal: (value) => validateDefault(field.value, value),
    setType: (type) => write(changeType(field.value, type)),
    setRequired: (required) => write(withRequired(field.value, required)),
    set: (name, value) => write(withSetting(field.value, name, value)),
    addOption: (id) => write(addOption(field.value, id)),
    archiveOption: (id, archived) => write(archiveOption(field.value, id, archived)),
    moveOption: (id, index) => write(moveOption(field.value, id, index)),
  }
}
