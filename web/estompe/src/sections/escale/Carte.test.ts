import { render } from '@testing-library/svelte'
import { expect, it, vi } from 'vitest'

const cadrages: unknown[][] = []
let montrer: (m: unknown) => void = () => {}

vi.mock('maplibre-gl/dist/maplibre-gl-worker.mjs?worker&url', () => ({ default: '' }))
vi.mock('maplibre-gl/dist/maplibre-gl.css', () => ({}))
vi.mock('maplibre-gl', async () => {
  class Fausse {
    touchZoomRotate = { disableRotation() {} }
    addControl() {}
    on() {}
    once() {}
    remove() {}
    getCanvas() { return document.createElement('canvas') }
    fitBounds(...a: unknown[]) { cadrages.push(a) }
    easeTo(...a: unknown[]) { cadrages.push(a) }
  }
  return { Map: Fausse, AttributionControl: class {}, ScaleControl: class {}, Marker: class {}, setWorkerUrl() {} }
})
vi.mock('../../socle/carte/style-ign', async (orig) => ({ ...(await orig<typeof import('../../socle/carte/style-ign')>()), styleIgn: () => ({}) }))

it('garde le cadrage demandé avant que la carte soit prête, puis cadre un seul point sans marge durable', async () => {
  vi.stubGlobal('fetch', () => new Promise((r) => { montrer = () => r(new Response('{}')) }))
  const { default: Carte } = await import('./Carte.svelte')
  const vue = render(Carte)
  vue.component.cadrer([{ lat: 48, lon: -1 }, { lat: 45, lon: 6 }])
  expect(cadrages).toEqual([])
  montrer(null)
  await vi.waitFor(() => expect(cadrages).toHaveLength(1))
  expect(cadrages[0][0]).toEqual([[-1, 45], [6, 48]])
  expect(cadrages[0][1]).toMatchObject({ duration: 0 })
  vue.component.cadrer([{ lat: 48, lon: -1 }])
  expect(cadrages[1][0]).toMatchObject({ center: [-1, 48], duration: 600 })
  expect(cadrages[1][0]).not.toHaveProperty('padding')
  vi.unstubAllGlobals()
})
