import { createSSRApp, defineComponent, h, ref, type PropType } from 'vue'
import { renderToString } from 'vue/server-renderer'
import { describe, expect, it } from 'vitest'
import fields from '../core/contract/fixtures/fields.js'
import values from '../core/contract/fixtures/values.js'
import type { Field, FieldValue } from '../core/contract/types.js'
import { FIELD_TYPES } from '../core/editor.js'
import DynamicField from './DynamicField.vue'
import SignaturePad from './SignaturePad.vue'
import {
  missingComponents,
  provideFieldComponents,
  registerFieldComponents,
  type FieldComponents,
  type FieldMode,
} from './registry.js'
import type { FieldState } from './useField.js'
import { useFieldEditor } from './useFieldEditor.js'

// A component the host would register: it says what it was given.
const shows = (name: string) =>
  defineComponent({
    props: {
      field: { type: Object as PropType<Field>, required: true },
      mode: { type: String as PropType<FieldMode>, required: true },
      state: { type: Object as PropType<FieldState>, required: true },
      modelValue: { type: Object as PropType<FieldValue | null>, default: null },
    },
    setup: (props) => () =>
      h(
        'i',
        `${name} ${props.field.key}: ${props.state.cellText.value}${props.state.refusal.value ? ' !' + props.state.refusal.value.rule : ''}`,
      ),
  })

const components: FieldComponents = Object.fromEntries(
  FIELD_TYPES.filter((t) => t !== 'reference').map((t) => [
    t,
    { edit: shows(`${t}-edit`), read: shows(`${t}-read`), cell: shows(`${t}-cell`) },
  ]),
)
const text = (html: string) =>
  html
    .replace(/<!--.*?-->/g, '')
    .replace(/<[^>]+>/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()

async function render(field: Field, props: Record<string, unknown>, slots?: Record<string, () => unknown>) {
  const app = createSSRApp({ render: () => h(DynamicField, { field, ...props }, slots) })
  const missing = registerFieldComponents(app, components)
  return { html: text(await renderToString(app)), missing }
}

describe('the dispatcher', () => {
  it('draws each type with the component registered for it and the mode, given its state', async () => {
    for (const [i, field] of fields.entries()) {
      if (field.type === 'reference') continue
      for (const mode of ['edit', 'read', 'cell'] as const) {
        const { html } = await render(field, { mode, modelValue: values[i] })
        expect(html).toMatch(new RegExp(`^${field.type}-${mode} ${field.key}: \\S`))
      }
    }
  })

  it('draws a form’s field in edit mode by default, with why its value is refused', async () => {
    const { html } = await render(fields[0]!, { modelValue: null })
    expect(html).toBe('text-edit plate: !required')
  })

  it('hands the state the host’s formats, so a cell says a value in them', async () => {
    const axles = fields.find((f) => f.key === 'axles')!
    const say = { number: (n: number, digits: number) => `${n.toFixed(digits)} (host)` }
    const { html } = await render(axles, { mode: 'cell', modelValue: { type: 'integer', value: 4 }, say })
    expect(html).toBe('integer-cell axles: 4 (host)')
  })

  it('draws a type with no component as its missing slot, or nothing', async () => {
    const driver = fields.find((f) => f.type === 'reference')!
    expect((await render(driver, {}, { missing: () => h('b', 'no input for a reference') })).html).toBe(
      'no input for a reference',
    )
    expect((await render(driver, {})).html).toBe('')
  })

  it('reports at start-up the types and modes with no component', async () => {
    const { missing } = await render(fields[0]!, {})
    expect(missing).toEqual([
      { type: 'reference', mode: 'edit' },
      { type: 'reference', mode: 'read' },
      { type: 'reference', mode: 'cell' },
    ])
    expect(missingComponents({ text: { edit: shows('t') } }, ['edit']).map((m) => m.type)).toEqual(
      FIELD_TYPES.filter((t) => t !== 'text'),
    )
  })
})

describe('a subtree’s components', () => {
  it('replace the application’s mode by mode, keeping the modes they do not give', async () => {
    const plate = fields[0]!
    const draw = async (mode: FieldMode) => {
      const app = createSSRApp({
        setup() {
          provideFieldComponents({ text: { edit: shows('compact') } })
          return () => h(DynamicField, { field: plate, mode, modelValue: values[0] })
        },
      })
      registerFieldComponents(app, components)
      return text(await renderToString(app))
    }
    expect(await draw('edit')).toMatch(/^compact plate/)
    expect(await draw('read')).toMatch(/^text-read plate/)
    expect(await draw('cell')).toMatch(/^text-cell plate/)
  })
})

describe('the signature pad', () => {
  it('draws a canvas and a button, unstyled, its state in data attributes', async () => {
    const app = createSSRApp({ render: () => h(SignaturePad, { label: 'Sign here', clearLabel: 'Clear' }) })
    const html = await renderToString(app)
    expect(html).toContain('data-state="empty"')
    expect(html).toContain('role="img" aria-label="Sign here"')
    expect(html).not.toMatch(/class="(?!mf-)/)
    expect(text(html)).toBe('Clear')
  })
})

describe('the editor of a definition', () => {
  it('draws the settings of the type and writes each change to the field', () => {
    const field = ref<Field>({ id: 'f', key: 'weight', type: 'text' })
    const editor = useFieldEditor(field)
    expect(editor.settings.value.map((s) => s.name)).toEqual(['min_length', 'max_length', 'pattern'])
    editor.setType('decimal')
    editor.set('scale', 2)
    editor.set('min', '5')
    editor.set('max', '1')
    editor.setRequired(true)
    expect(field.value).toEqual({
      id: 'f',
      key: 'weight',
      required: true,
      type: 'decimal',
      scale: 2,
      min: '5',
      max: '1',
    })
    expect(editor.problemsOf('min')).toEqual(['The least is more than the most.'])
    expect(editor.defaultField.value.required).toBe(false)
    expect(editor.defaultRefusal({ type: 'decimal', value: '1.234' })).toMatchObject({
      rule: 'too_many_decimals',
    })
    editor.setType('choice')
    editor.addOption('a')
    editor.addOption('b')
    editor.archiveOption('a')
    editor.moveOption('b', 0)
    expect(field.value).toMatchObject({ type: 'choice', options: [{ id: 'b' }, { id: 'a', archived: true }] })
  })
})
