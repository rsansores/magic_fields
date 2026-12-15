// A text field's pattern, as JavaScript reads it. The crate compiles it with
// Rust's `regex`, which a browser has not; the two read the patterns a
// person writes for a field — classes, counts, anchors, alternatives — the
// same, and differ at the edges (`\w` is Unicode in Rust, `(?i)` flags,
// look-around, which Rust refuses). A pattern JavaScript cannot read is no
// check here: the crate still checks it.

import { MAX_PATTERN } from './limits.js'

const compiled = new Map<string, RegExp | null>()

/** `source` compiled as a Unicode `RegExp`, or `null` when JavaScript cannot read it or it is too long. */
export function compilePattern(source: string): RegExp | null {
  let regex = compiled.get(source)
  if (regex === undefined) {
    regex = null
    if ([...source].length <= MAX_PATTERN)
      try {
        regex = new RegExp(source, 'u')
      } catch {
        regex = null
      }
    if (compiled.size > 256) compiled.clear()
    compiled.set(source, regex)
  }
  return regex
}
