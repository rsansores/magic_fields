// magic_fields_vue/core: what the crate serializes, typed, the crate's
// checks rule for rule, and what a form, a listing and an editor of
// definitions work out from them — no framework.

export * from './contract/types.js'
export {
  MAX_TEXT,
  MAX_EMAIL,
  MAX_PHONE,
  MAX_INTEGER,
  MAX_CHOICES,
  MAX_REFERENCES,
  MAX_KIND,
  MAX_OPTIONS,
  MAX_PATTERN,
  MIN_DATE,
  MAX_DATE,
  MIN_DATETIME,
  MAX_DATETIME,
  MAX_DECIMAL_TEXT,
} from './limits.js'
export { isDecimal, scaleOf, compareDecimal } from './decimal.js'
export { dateKey, readMoment } from './moments.js'
export type { Moment } from './moments.js'
export { compilePattern } from './pattern.js'
export {
  validate,
  validateRecord,
  validators,
  typeOf,
  charactersOf,
  looksLikeEmail,
  looksLikePhone,
} from './validate.js'
export {
  sameValue,
  cellText,
  refusalText,
  fromText,
  toText,
  momentFromLocal,
  momentToLocal,
  changes,
  TEXT_TYPES,
} from './values.js'
export type { Labels, Say, SayOptions, TextType } from './values.js'
export {
  FIELD_TYPES,
  settingsOf,
  newField,
  changeType,
  withSetting,
  withRequired,
  addOption,
  archiveOption,
  moveOption,
  defaultField,
  validateDefault,
  definitionProblems,
} from './editor.js'
export type { Setting, SettingKind, DefinitionProblem, ProblemName } from './editor.js'
export { englishMessages, mergeMessages, fill, problemText } from './messages.js'
export type { Messages, DeepPartial } from './messages.js'
export { drawStrokes, INK } from './signature.js'
export type { Point, Stroke, Ink } from './signature.js'
