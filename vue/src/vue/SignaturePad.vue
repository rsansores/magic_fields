<script setup lang="ts">
// A signature, drawn with a finger, a pen or the mouse, unstyled: a canvas
// and a button to clear it, with `data-state` (`empty`, `drawing`,
// `signed`) and `data-disabled` for the host's stylesheet to read. The
// model is the drawing as a PNG `data:` URL, written when a stroke ends,
// and `null` once cleared. The ink is black on white whatever the theme: a
// signature is a paper thing, and reads the same on any screen and on a
// printout.
//
// What the pad shows is only what was drawn on it: a signature already
// saved is the host's to show beside it (an image from another origin
// would taint the canvas and make it unreadable).
import { onBeforeUnmount, onMounted, ref, useTemplateRef } from 'vue'
import { useSignaturePad } from './useSignaturePad.js'

const props = defineProps<{
  /** Read out for the drawing area: what is being signed. */
  label: string
  /** What the clearing button says. */
  clearLabel: string
  disabled?: boolean
}>()

const model = defineModel<string | null>({ default: null })

defineSlots<{
  /** The clearing button's content, for an icon beside the words. */
  clear?(props: { clear: () => void }): unknown
}>()

const canvas = useTemplateRef<HTMLCanvasElement>('canvas')
const pad = useSignaturePad(canvas, model, () => props.disabled)
const watching = ref<ResizeObserver | null>(null)

onMounted(() => {
  const fit = () => pad.fit(window.devicePixelRatio || 1)
  fit()
  if (typeof ResizeObserver !== 'undefined' && canvas.value) {
    watching.value = new ResizeObserver(fit)
    watching.value.observe(canvas.value)
  }
})
onBeforeUnmount(() => watching.value?.disconnect())

defineExpose({ clear: pad.clear })
</script>

<template>
  <div class="mf-signature" :data-state="pad.state.value" :data-disabled="disabled || undefined">
    <canvas
      ref="canvas"
      class="mf-signature-canvas"
      role="img"
      :aria-label="label"
      style="touch-action: none"
      @pointerdown="pad.down"
      @pointermove="pad.move"
      @pointerup="pad.up"
      @pointercancel="pad.up"
    />
    <button
      type="button"
      class="mf-signature-clear"
      :disabled="disabled || (pad.state.value === 'empty' && model == null)"
      @click="pad.clear"
    >
      <slot name="clear" :clear="pad.clear">{{ clearLabel }}</slot>
    </button>
  </div>
</template>
