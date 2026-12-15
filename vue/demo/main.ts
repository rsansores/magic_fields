import { createApp } from 'vue'
import { registerFieldComponents } from '../src/index.js'
import Demo from './Demo.vue'
import { components } from './inputs/index.js'
import './demo.css'

const app = createApp(Demo)
const missing = registerFieldComponents(app, components)
if (missing.length) console.warn('custom fields with no component', missing)
app.mount('#app')
