// A signature as data: strokes of points, in the pad's own units. The pad
// draws them, again whenever its box changes size, and writes them as a
// PNG; a test reads them without a browser.

/** A point of a stroke, in CSS pixels from the pad's top left corner. */
export interface Point {
  x: number
  y: number
}

/** One stroke: the points a pen went through between going down and up. */
export type Stroke = Point[]

/** What a pad draws on: the part of a `CanvasRenderingContext2D` it uses. */
export interface Ink {
  beginPath(): void
  moveTo(x: number, y: number): void
  lineTo(x: number, y: number): void
  arc(x: number, y: number, radius: number, start: number, end: number): void
  fill(): void
  stroke(): void
  clearRect(x: number, y: number, w: number, h: number): void
  setTransform(a: number, b: number, c: number, d: number, e: number, f: number): void
  lineWidth: number
  lineCap: CanvasLineCap
  lineJoin: CanvasLineJoin
  strokeStyle: string | CanvasGradient | CanvasPattern
  fillStyle: string | CanvasGradient | CanvasPattern
}

/** How a signature is inked: black on white whatever the theme — a signature is a paper thing. */
export const INK = { width: 2, color: '#000', paper: '#fff' } as const

/**
 * Draws `strokes` on `ink`, a box of `width` × `height` CSS pixels at
 * `ratio` device pixels each, on white: a stroke of one point is a dot.
 */
export function drawStrokes(
  ink: Ink,
  strokes: readonly Stroke[],
  width: number,
  height: number,
  ratio = 1,
): void {
  ink.setTransform(ratio, 0, 0, ratio, 0, 0)
  ink.clearRect(0, 0, width, height)
  ink.fillStyle = INK.paper
  ink.beginPath()
  ink.moveTo(0, 0)
  ink.lineTo(width, 0)
  ink.lineTo(width, height)
  ink.lineTo(0, height)
  ink.fill()
  ink.lineWidth = INK.width
  ink.lineCap = 'round'
  ink.lineJoin = 'round'
  ink.strokeStyle = INK.color
  ink.fillStyle = INK.color
  for (const stroke of strokes) {
    const [first, ...rest] = stroke
    if (!first) continue
    ink.beginPath()
    if (!rest.length) {
      ink.arc(first.x, first.y, INK.width / 2, 0, 2 * Math.PI)
      ink.fill()
      continue
    }
    ink.moveTo(first.x, first.y)
    for (const p of rest) ink.lineTo(p.x, p.y)
    ink.stroke()
  }
}

/**
 * Draws the segment from `from` to `to` on `ink` as `drawStrokes` left it
 * inked: a stroke grows by its last segment, not by drawing every stroke
 * again.
 */
export function drawSegment(ink: Ink, from: Point, to: Point): void {
  ink.beginPath()
  ink.moveTo(from.x, from.y)
  ink.lineTo(to.x, to.y)
  ink.stroke()
}
