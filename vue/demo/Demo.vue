<script setup lang="ts">
// The demo: a fleet's trucks and the custom fields its company added to
// them — a truck edited, the fleet listed, a definition edited, a delivery
// signed — every input the demo's own plain component, registered with the
// dispatcher as a host's design system would be.
import { computed, ref } from 'vue'
import {
  DynamicField,
  SignaturePad,
  FIELD_TYPES,
  useFieldEditor,
  useRecordFields,
  type Field,
  type FieldType,
  type FieldValue,
} from '../src/index.js'
import { definitions as initial, labels, names, trucks as fleet } from './trucks.js'

const definitions = ref<Field[]>(structuredClone(initial))
const trucks = ref(structuredClone(fleet))
const defaults = ref<Record<string, FieldValue | null>>({})

// A truck edited, or a new one.
const open = ref<string | null>(fleet[0]!.id)
const truck = computed(() => trucks.value.find((t) => t.id === open.value))
const record = useRecordFields(definitions, {
  held: () => truck.value?.values,
  defaults,
  labels,
})
const label = (f: Field) => names[f.key] ?? f.key

function save() {
  if (!record.valid.value) return
  const values = { ...(truck.value?.values ?? {}) }
  for (const [id, value] of record.changes.value)
    if (value) values[id] = value
    else delete values[id]
  if (truck.value) truck.value.values = values
  else {
    const id = crypto.randomUUID()
    trucks.value.push({ id, name: `Truck ${trucks.value.length + 1}`, values })
    open.value = id
  }
}

// A definition edited.
const editing = ref(initial[0]!.id)
const definition = computed<Field>({
  get: () => definitions.value.find((d) => d.id === editing.value)!,
  set: (next) => {
    definitions.value = definitions.value.map((d) => (d.id === next.id ? next : d))
  },
})
const editor = useFieldEditor(definition)
const setting = (name: string) => (definition.value as Record<string, unknown>)[name]
const count = (e: Event) => {
  const text = (e.target as HTMLInputElement).value
  return text === '' ? null : Number(text)
}
const bound = (e: Event) => {
  const text = (e.target as HTMLInputElement).value
  return text === '' ? null : definition.value.type === 'integer' ? Number(text) : text
}
const newOption = () => editor.addOption(crypto.randomUUID())

const signature = ref<string | null>(null)
</script>

<template>
  <header>
    <h1>magic_fields</h1>
    <p>
      The fields a transport company added to its trucks, typed and checked as the crate checks them. Every
      input here is the demo's own plain component, registered for its type: a host registers its design
      system's.
      <a href="https://github.com/rsansores/magic_fields">The repository</a>.
    </p>
  </header>

  <main>
    <section>
      <h2>A truck</h2>
      <nav>
        <button
          v-for="t in trucks"
          :key="t.id"
          type="button"
          :aria-pressed="open === t.id"
          @click="open = t.id"
        >
          {{ t.name }}
        </button>
        <button type="button" :aria-pressed="open === null" @click="open = null">New truck</button>
      </nav>
      <form @submit.prevent="save">
        <div
          v-for="f in definitions"
          :key="f.id"
          class="row"
          :data-invalid="!!record.state(f.id).refusal.value || undefined"
        >
          <span class="label">{{ label(f) }}<b v-if="f.required"> *</b></span>
          <DynamicField
            v-model="record.values[f.id]"
            :field="f"
            :held="truck?.values[f.id] ?? null"
            :labels="labels"
          >
            <template #missing>no input for a {{ f.type }}</template>
          </DynamicField>
          <small v-if="record.state(f.id).refusalText.value" class="problem">{{
            record.state(f.id).refusalText.value
          }}</small>
        </div>
        <p>
          <button type="submit" :disabled="!record.valid.value || !record.changes.value.length">Save</button>
          <button type="button" @click="record.reset()">Undo</button>
        </p>
        <details open>
          <summary>What the form sends: <code>Values::write</code>'s writes</summary>
          <pre>{{ JSON.stringify(record.changes.value, null, 2) }}</pre>
        </details>
      </form>
    </section>

    <section>
      <h2>The fleet</h2>
      <div class="table">
        <table>
          <thead>
            <tr>
              <th>Truck</th>
              <th v-for="f in definitions" :key="f.id">{{ label(f) }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="t in trucks" :key="t.id">
              <th>{{ t.name }}</th>
              <td v-for="f in definitions" :key="f.id">
                <DynamicField :field="f" mode="cell" :model-value="t.values[f.id] ?? null" :labels="labels" />
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>

    <section>
      <h2>A definition</h2>
      <nav>
        <button
          v-for="d in definitions"
          :key="d.id"
          type="button"
          :aria-pressed="editing === d.id"
          @click="editing = d.id"
        >
          {{ label(d) }}
        </button>
      </nav>
      <div class="row">
        <span class="label">Type</span>
        <select
          :value="definition.type"
          @change="editor.setType(($event.target as HTMLSelectElement).value as FieldType)"
        >
          <option v-for="t in FIELD_TYPES" :key="t" :value="t">{{ t }}</option>
        </select>
      </div>
      <label class="row">
        <span class="label">Required</span>
        <input
          type="checkbox"
          :checked="definition.required"
          @change="editor.setRequired(($event.target as HTMLInputElement).checked)"
        />
      </label>
      <div v-for="s in editor.settings.value" :key="s.name" class="row">
        <span class="label">{{ s.name }}</span>
        <input
          v-if="s.kind === 'count'"
          type="number"
          min="0"
          :max="s.most"
          :value="setting(s.name)"
          @input="editor.set(s.name, count($event))"
        />
        <input
          v-else-if="s.kind === 'bound'"
          :value="setting(s.name)"
          :placeholder="definition.type === 'datetime' ? '2026-12-15T09:30:00Z' : ''"
          @input="editor.set(s.name, bound($event))"
        />
        <input
          v-else-if="s.kind === 'pattern' || s.kind === 'kind'"
          :value="setting(s.name)"
          @input="editor.set(s.name, ($event.target as HTMLInputElement).value || null)"
        />
        <span v-else-if="s.kind === 'options' && 'options' in definition" class="choices">
          <span v-for="(o, i) in definition.options" :key="o.id">
            {{ labels.option!(definition, o.id) }}
            <button type="button" @click="editor.archiveOption(o.id, !o.archived)">
              {{ o.archived ? 'restore' : 'archive' }}
            </button>
            <button v-if="i" type="button" @click="editor.moveOption(o.id, i - 1)">↑</button>
          </span>
          <button type="button" @click="newOption">add an option</button>
        </span>
        <small v-for="p in editor.problemsOf(s.name)" :key="p" class="problem">{{ p }}</small>
      </div>
      <small v-for="p in editor.problemsOf('key')" :key="p" class="problem">{{ p }}</small>
      <div class="row">
        <span class="label">Default</span>
        <DynamicField v-model="defaults[definition.id]" :field="editor.defaultField.value" :labels="labels" />
        <small v-if="editor.defaultRefusal(defaults[definition.id] ?? null)" class="problem">
          Not a value a new truck may hold.
        </small>
      </div>
      <details>
        <summary>The definition, as the crate reads it</summary>
        <pre>{{ JSON.stringify(definition, null, 2) }}</pre>
      </details>
    </section>

    <section>
      <h2>A delivery signed</h2>
      <SignaturePad v-model="signature" label="Received by" clear-label="Clear" />
      <p>{{ signature ? `A PNG of ${signature.length} characters` : 'Not signed' }}</p>
    </section>
  </main>
</template>
