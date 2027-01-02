// What the crate holds at all, whatever a field says: the same constants,
// held to the crate's by the contract test (`contract.test.ts`).

/** The most characters a text may have, whatever its field: 512. */
export const MAX_TEXT = 512
/** The most characters an email address may have (RFC 5321's path limit). */
export const MAX_EMAIL = 254
/** The most characters a phone number may have, its spaces and signs counted. */
export const MAX_PHONE = 32
/** The largest integer a field holds, `Number.MAX_SAFE_INTEGER`; the least is its negative. */
export const MAX_INTEGER = Number.MAX_SAFE_INTEGER
/** The most options a multiple choice may hold, whatever its field says. */
export const MAX_CHOICES = 64
/** The most rows a field of several references may hold, whatever its field says. */
export const MAX_REFERENCES = 64
/** The most characters a reference kind's name may have. */
export const MAX_KIND = 40
/** The most characters a field's key may have. */
export const MAX_KEY = 255
/** The most options a choice or a multiple choice may offer, archived ones included. */
export const MAX_OPTIONS = 1000
/** The most characters a pattern's source may have. */
export const MAX_PATTERN = 1000
/** The earliest date a field holds: 24 November 4714 BC. */
export const MIN_DATE = '-4713-11-24'
/** The latest date a field holds. */
export const MAX_DATE = '9999-12-31'
/** The earliest moment a field holds. */
export const MIN_DATETIME = '0000-01-01T00:00:00Z'
/** The latest moment a field holds, to the microsecond. */
export const MAX_DATETIME = '9999-12-31T23:59:59.999999Z'
/**
 * The most characters a decimal is written in: 30, of digits, a sign and a
 * point, with a whole part no larger than 2⁹⁶ − 1.
 */
export const MAX_DECIMAL_TEXT = 30
