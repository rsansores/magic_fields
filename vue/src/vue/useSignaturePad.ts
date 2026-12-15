import { computed, ref, watch, type ComputedRef, type Ref } from 'vue'
import { drawSegment, drawStrokes, type Ink, type Point, type Stroke } from '../core/signature.js'

/** What the pad draws on: the part of a `<canvas>` it uses. */
export interface Paper {
  getContext(kind: '2d'): Ink | null
  getBoundingClientRect(): { left: number; top: number; width: number; height: number }
  toDataURL(type: 'image/png'): string
  setPointerCapture?(pointerId: number): void
  width: number
  height: number
}

/** The part of a pointer event the pad reads. */
export interface PenEvent {
  pointerId: number
  clientX: number
  clientY: number
  /** The primary button, or a touch or a pen in contact. */
  buttons?: number
}

/** A signature pad's state and its handlers. */
export interface SignaturePad {
  /** The strokes drawn since the pad was last cleared. */
  strokes: Ref<Stroke[]>
  /** `empty` until a stroke is drawn, `drawing` while one is, then `signed`. */
  state: ComputedRef<'empty' | 'drawing' | 'signed'>
  down(e: PenEvent): void
  move(e: PenEvent): void
  up(): void
  /** Wipes the pad: the model becomes `null`. */
  clear(): void
  /** Sizes the canvas to its box at `ratio` device pixels per CSS pixel, and draws the strokes again. */
  fit(ratio?: number): void
}

/**
 * The logic of a signature pad over `paper` (a `<canvas>`, or anything that
 * draws like one): strokes from pointer events, drawn as they come, and
 * the PNG of them written to `model` when a stroke ends — `null` once
 * cleared. `disabled` takes no stroke.
 */
export function useSignaturePad(
  paper: Ref<Paper | null | undefined>,
  model: Ref<string | null>,
  disabled: () => boolean = () => false,
): SignaturePad {
  const strokes = ref<Stroke[]>([])
  const drawing = ref(false)
  let ratio = 1

  const redraw = () => {
    const p = paper.value
    const ink = p?.getContext('2d')
    if (!p || !ink) return
    const box = p.getBoundingClientRect()
    drawStrokes(ink, strokes.value, box.width, box.height, ratio)
  }
  const at = (e: PenEvent): Point => {
    const box = paper.value!.getBoundingClientRect()
    return { x: e.clientX - box.left, y: e.clientY - box.top }
  }

  // A model cleared from outside wipes the pad.
  watch(model, (v) => {
    if (v == null && strokes.value.length && !drawing.value) {
      strokes.value = []
      redraw()
    }
  })

  return {
    strokes,
    state: computed(() => (drawing.value ? 'drawing' : strokes.value.length ? 'signed' : 'empty')),
    down(e) {
      if (disabled() || !paper.value) return
      paper.value.setPointerCapture?.(e.pointerId)
      drawing.value = true
      strokes.value = [...strokes.value, [at(e)]]
      redraw()
    },
    move(e) {
      if (!drawing.value || !paper.value) return
      const stroke = strokes.value[strokes.value.length - 1]!
      const from = stroke[stroke.length - 1]!
      const to = at(e)
      stroke.push(to)
      const ink = paper.value.getContext('2d')
      if (ink) drawSegment(ink, from, to)
    },
    up() {
      if (!drawing.value) return
      drawing.value = false
      model.value = paper.value?.toDataURL('image/png') ?? null
    },
    clear() {
      strokes.value = []
      drawing.value = false
      redraw()
      model.value = null
    },
    fit(r = 1) {
      const p = paper.value
      if (!p) return
      ratio = r
      const box = p.getBoundingClientRect()
      p.width = Math.round(box.width * r)
      p.height = Math.round(box.height * r)
      redraw()
    },
  }
}
