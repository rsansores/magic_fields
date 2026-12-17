// The words the package says, in English: why a value is refused, yes and
// no, a definition's problems. A host says them its own way by handing its
// own (`messages`), whole or in part; every word of a value itself — an
// option's label, a referenced row's name — is the host's.

import type { FieldRefusal, FieldType } from './contract/types.js'
import type { DefinitionProblem } from './editor.js'

/** What the package says, by name. A `{name}` in a text is filled in. */
export interface Messages {
  /** Why a value is refused, by the rule's name. */
  refused: Record<FieldRefusal['rule'], string>
  /** What a definition lacks or contradicts, by the problem's name. */
  problems: Record<DefinitionProblem['problem'], string>
  /** What each type is called. */
  types: Record<FieldType, string>
  yes: string
  no: string
}

/** The package's own words, in English. */
export const englishMessages: Messages = {
  refused: {
    required: 'A value is required.',
    wrong_type: 'Expected: {expected}.',
    empty: 'An empty value is no value.',
    too_short: 'At least {min} characters.',
    too_long: 'At most {max} characters.',
    nul_character: 'It holds a character that cannot be kept.',
    pattern: 'It is not in the expected form.',
    too_small: 'At least {min}.',
    too_large: 'At most {max}.',
    too_many_decimals: 'At most {scale} digits after the point.',
    too_precise: 'Finer than a microsecond.',
    not_email: 'Not an email address.',
    not_phone: 'Not a phone number: 7 to 15 digits.',
    unknown_choice: 'Not one of the options.',
    archived_choice: 'This option is no longer offered.',
    repeated_choice: 'An option is chosen twice.',
    too_few_choices: 'Choose at least {min}.',
    too_many_choices: 'Choose at most {max}.',
    repeated_reference: 'The same row is there twice.',
    too_few_references: 'At least {min} rows.',
    too_many_references: 'At most {max} rows.',
    reference_kind: 'Must be of the kind {expected}.',
    reference_not_found: 'It is not there anymore.',
  },
  problems: {
    no_key: 'A field needs a key.',
    bad_key: 'A key is lowercase letters, digits and _, starting with a letter.',
    min_above_max: 'The least is more than the most.',
    too_long: 'At most {max}.',
    bad_bound: 'Not a value of the type.',
    bad_pattern: 'Not a pattern this browser can read.',
    no_options: 'A choice needs an option.',
    repeated_option: 'An option is there twice.',
    no_kind: 'A reference needs a kind.',
    bad_kind: 'A kind is lowercase letters, digits and _, starting with a letter.',
  },
  types: {
    text: 'text',
    integer: 'whole number',
    decimal: 'number',
    boolean: 'yes or no',
    date: 'date',
    datetime: 'date and time',
    email: 'email',
    phone: 'phone',
    choice: 'choice',
    multi_choice: 'multiple choice',
    reference: 'reference',
    multi_reference: 'several references',
  },
  yes: 'Yes',
  no: 'No',
}

/** `base` with what `own` says instead, part by part. */
export function mergeMessages(base: Messages, own: DeepPartial<Messages> = {}): Messages {
  return {
    refused: { ...base.refused, ...own.refused },
    problems: { ...base.problems, ...own.problems },
    types: { ...base.types, ...own.types },
    yes: own.yes ?? base.yes,
    no: own.no ?? base.no,
  }
}

/** Every part of `T` optional, a level down too. */
export type DeepPartial<T> = { [K in keyof T]?: T[K] extends object ? Partial<T[K]> : T[K] }

/** `text` with each `{name}` filled from `values`. */
export function fill(text: string, values: Record<string, string | number>): string {
  return text.replace(/\{(\w+)\}/g, (all, name: string) => (name in values ? String(values[name]) : all))
}

/** What `problem` says, in `messages`' words. */
export function problemText(problem: DefinitionProblem, messages: Messages = englishMessages): string {
  return fill(messages.problems[problem.problem], problem.max == null ? {} : { max: problem.max })
}
