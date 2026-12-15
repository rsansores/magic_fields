import { nextTick, ref } from 'vue'
import { describe, expect, it } from 'vitest'
import type { Ink } from '../core/signature.js'
import { useSignaturePad, type Paper } from './useSignaturePad.js'

// A canvas that writes down what is drawn on it.
function paper() {
  const drawn: string[] = []
  const ink: Ink = {
    beginPath: () => drawn.push('begin'),
    moveTo: (x, y) => drawn.push(`move ${x},${y}`),
    lineTo: (x, y) => drawn.push(`line ${x},${y}`),
    arc: (x, y) => drawn.push(`dot ${x},${y}`),
    fill: () => drawn.push('fill'),
    stroke: () => drawn.push('stroke'),
    clearRect: () => drawn.push('clear'),
    setTransform: (a) => drawn.push(`scale ${a}`),
    lineWidth: 1,
    lineCap: 'butt',
    lineJoin: 'miter',
    strokeStyle: '',
    fillStyle: '',
  }
  const canvas: Paper = {
    getContext: () => ink,
    getBoundingClientRect: () => ({ left: 10, top: 20, width: 300, height: 100 }),
    toDataURL: () => `data:image/png;base64,${drawn.length}`,
    width: 0,
    height: 0,
  }
  return { canvas, drawn, ink }
}

const at = (x: number, y: number) => ({ pointerId: 1, clientX: x + 10, clientY: y + 20 })

describe('a signature pad', () => {
  it('draws a stroke as it comes, and writes the PNG when it ends', () => {
    const { canvas, drawn, ink } = paper()
    const model = ref<string | null>(null)
    const pad = useSignaturePad(ref(canvas), model)
    pad.fit(2)
    expect([canvas.width, canvas.height]).toEqual([600, 200])
    pad.down(at(1, 1))
    expect(pad.state.value).toBe('drawing')
    const before = drawn.length
    pad.move(at(5, 5))
    pad.move(at(9, 2))
    // Each move draws its own segment, not every stroke again.
    expect(drawn.slice(before)).toEqual([
      'begin',
      'move 1,1',
      'line 5,5',
      'stroke',
      'begin',
      'move 5,5',
      'line 9,2',
      'stroke',
    ])
    expect(drawn).toContain('scale 2')
    expect([ink.strokeStyle, ink.lineCap]).toEqual(['#000', 'round'])
    expect(model.value).toBeNull()
    pad.up()
    expect(pad.state.value).toBe('signed')
    expect(model.value).toMatch(/^data:image\/png;base64,/)
    expect(pad.strokes.value).toEqual([
      [
        { x: 1, y: 1 },
        { x: 5, y: 5 },
        { x: 9, y: 2 },
      ],
    ])
  })

  it('draws a tap as a dot', () => {
    const { canvas, drawn } = paper()
    const pad = useSignaturePad(ref(canvas), ref(null))
    pad.down(at(4, 4))
    pad.up()
    expect(drawn.slice(-2)).toEqual(['dot 4,4', 'fill'])
  })

  it('clears to nothing, and is cleared when its model is', async () => {
    const { canvas } = paper()
    const model = ref<string | null>(null)
    const pad = useSignaturePad(ref(canvas), model)
    pad.down(at(1, 1))
    pad.up()
    pad.clear()
    expect([pad.state.value, model.value, pad.strokes.value]).toEqual(['empty', null, []])
    await nextTick()
    pad.down(at(1, 1))
    pad.up()
    await nextTick()
    model.value = null
    await nextTick()
    expect(pad.state.value).toBe('empty')
  })

  it('takes no stroke when disabled', () => {
    const { canvas } = paper()
    const model = ref<string | null>(null)
    const pad = useSignaturePad(ref(canvas), model, () => true)
    pad.down(at(1, 1))
    pad.move(at(2, 2))
    pad.up()
    expect([pad.state.value, model.value]).toEqual(['empty', null])
  })
})
