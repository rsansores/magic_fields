// A made-up fleet: the custom fields a transport company added to its
// trucks, as its server would hand them over — the crate's JSON — with the
// labels only the application keeps.
import type { Field, FieldValue, Labels } from '../src/index.js'

const id = (n: number) => `0193a4b2-7c00-7000-8000-${String(n).padStart(12, '0')}`

export const SMALL = id(101)
export const LARGE = id(102)
export const TANKER = id(103)
export const CITY = id(201)
export const HIGHWAY = id(202)
export const HAZMAT = id(203)

export const definitions: Field[] = [
  {
    id: id(1),
    key: 'plate',
    required: true,
    type: 'text',
    min_length: 7,
    max_length: 7,
    pattern: '^[A-Z]{3}-[0-9]{3}$',
  },
  { id: id(2), key: 'axles', type: 'integer', min: 2, max: 9 },
  { id: id(3), key: 'capacity', type: 'decimal', min: '0.5', max: '40000', scale: 2 },
  { id: id(4), key: 'refrigerated', type: 'boolean' },
  { id: id(5), key: 'registered', type: 'date', min: '2000-01-01' },
  { id: id(6), key: 'inspected', type: 'datetime' },
  { id: id(7), key: 'owner_email', type: 'email' },
  { id: id(8), key: 'owner_phone', type: 'phone' },
  {
    id: id(9),
    key: 'size',
    type: 'choice',
    options: [{ id: SMALL }, { id: LARGE }, { id: TANKER, archived: true }],
  },
  {
    id: id(10),
    key: 'routes',
    type: 'multi_choice',
    options: [{ id: CITY }, { id: HIGHWAY }, { id: HAZMAT }],
    max: 2,
  },
  { id: id(11), key: 'driver', type: 'reference', kind: 'user' },
  { id: id(12), key: 'crew', type: 'multi_reference', kind: 'user', max: 2 },
]

/** The labels of the fields, kept by the application. */
export const names: Record<string, string> = {
  plate: 'Plate',
  axles: 'Axles',
  capacity: 'Capacity (kg)',
  refrigerated: 'Refrigerated',
  registered: 'Registered on',
  inspected: 'Last inspected',
  owner_email: 'Owner’s email',
  owner_phone: 'Owner’s phone',
  size: 'Size',
  routes: 'Routes',
  driver: 'Driver',
  crew: 'Crew',
}

const optionNames: Record<string, string> = {
  [SMALL]: 'Small',
  [LARGE]: 'Large',
  [TANKER]: 'Tanker',
  [CITY]: 'City',
  [HIGHWAY]: 'Highway',
  [HAZMAT]: 'Hazardous goods',
}

export const users = [
  { id: id(301), name: 'Ana Pérez' },
  { id: id(302), name: 'Luis Gómez' },
]

export const labels: Labels = {
  option: (_, option) => optionNames[option] ?? 'New option',
  reference: (r) => users.find((u) => u.id === r.id)?.name ?? r.id,
}

const v = (key: string) => definitions.find((d) => d.key === key)!.id

/** The trucks and the values they hold, by field id. */
export const trucks: { id: string; name: string; values: Record<string, FieldValue> }[] = [
  {
    id: id(401),
    name: 'Truck 1',
    values: {
      [v('plate')]: { type: 'text', value: 'ABC-123' },
      [v('axles')]: { type: 'integer', value: 3 },
      [v('capacity')]: { type: 'decimal', value: '12500.50' },
      [v('refrigerated')]: { type: 'boolean', value: true },
      [v('registered')]: { type: 'date', value: '2021-03-14' },
      [v('size')]: { type: 'choice', value: TANKER },
      [v('routes')]: { type: 'multi_choice', value: [CITY, HIGHWAY] },
      [v('driver')]: { type: 'reference', value: { kind: 'user', id: users[0]!.id } },
      [v('crew')]: {
        type: 'multi_reference',
        value: users.map((u) => ({ kind: 'user', id: u.id })),
      },
    },
  },
  {
    id: id(402),
    name: 'Truck 2',
    values: {
      [v('plate')]: { type: 'text', value: 'XYZ-987' },
      [v('axles')]: { type: 'integer', value: 2 },
      [v('owner_email')]: { type: 'email', value: 'fleet@example.com' },
      [v('owner_phone')]: { type: 'phone', value: '+52 (999) 123-4567' },
      [v('inspected')]: { type: 'datetime', value: '2026-11-30T15:00:00Z' },
      [v('size')]: { type: 'choice', value: SMALL },
    },
  },
]
