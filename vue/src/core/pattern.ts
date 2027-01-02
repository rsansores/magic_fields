// A text field's pattern, as JavaScript reads it. The crate compiles it with
// Rust's `regex`, which a browser has not. The two read classes, counts,
// anchors and alternatives alike, but not the Perl classes nor `.`: Rust's
// `\d`, `\w` and `\s` are Unicode, JavaScript's ASCII, and Rust's `.` takes
// every character but `\n`, where JavaScript's also refuses `\r`, U+2028 and
// U+2029. They are written here so the browser reads them as the crate
// does: the Perl classes in Unicode properties, `.` as `[^\n]`. What has
// no such spelling (`\b`, `\B`, a negated `\W` inside a class, `(?i)` and
// the other flags, look-around, which Rust refuses) is no check here: the
// crate still checks it.

import { MAX_PATTERN } from './limits.js'

const compiled = new Map<string, RegExp | null>()

const WORD = '\\p{Alphabetic}\\p{M}\\p{Nd}\\p{Pc}\\p{Join_Control}'

// Each Perl class as Rust reads it: outside a class, and inside one
// (`null` where a class cannot hold it).
const PERL: Record<string, [string, string | null]> = {
  d: ['\\p{Nd}', '\\p{Nd}'],
  D: ['\\P{Nd}', '\\P{Nd}'],
  s: ['\\p{White_Space}', '\\p{White_Space}'],
  S: ['\\P{White_Space}', '\\P{White_Space}'],
  w: [`[${WORD}]`, WORD],
  W: [`[^${WORD}]`, null],
}

/** `source` with Rust's Perl classes in Unicode properties and its `.` as `[^\n]`, or `null` when one has no such spelling. */
function unicodeClasses(source: string): string | null {
  let out = ''
  let inClass = false
  for (let i = 0; i < source.length; i++) {
    const c = source[i]!
    if (c === '\\' && i + 1 < source.length) {
      const next = source[++i]!
      if (next === 'b' || next === 'B') return null
      const perl = PERL[next]
      if (perl) {
        const spelled = perl[inClass ? 1 : 0]
        if (spelled == null) return null
        out += spelled
      } else out += c + next
      continue
    }
    if (c === '.' && !inClass) {
      out += '[^\\n]'
      continue
    }
    if (c === '[' && !inClass) inClass = true
    else if (c === ']' && inClass) inClass = false
    out += c
  }
  return out
}

/** `source` compiled as a Unicode `RegExp` read as the crate reads it, or `null` when JavaScript cannot read it so, it is too long or it holds U+0000. */
export function compilePattern(source: string): RegExp | null {
  let regex = compiled.get(source)
  if (regex === undefined) {
    regex = null
    const held = [...source].length <= MAX_PATTERN && !source.includes('\0')
    const unicode = held ? unicodeClasses(source) : null
    if (unicode != null)
      try {
        regex = new RegExp(unicode, 'u')
      } catch {
        regex = null
      }
    if (compiled.size > 256) compiled.clear()
    compiled.set(source, regex)
  }
  return regex
}
