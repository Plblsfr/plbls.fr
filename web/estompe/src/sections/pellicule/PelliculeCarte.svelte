<script lang="ts" module>
  let camera: { center: [number, number]; zoom: number } | null = null
</script>

<script lang="ts">
  import { Attente } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import type { GeoJSONSource, Map as CarteML, } from 'maplibre-gl'
  import { bornes, FRANCE } from '../escale/geo'
  import { lireStyle, styleIgn, varianteDeTheme } from '../escale/style-ign'
  import type { Lieu } from './api'
  import { zoneDe } from './vues'

  let { lieux, onzone }: { lieux: Lieu[]; onzone: (zone: string) => void } = $props()

  let conteneur = $state<HTMLDivElement>()
  let carte = $state.raw<CarteML | null>(null)
  let panne = $state(false)
  let vue = false
  let fini = false

  const donnees = () => ({ type: 'FeatureCollection' as const, features: lieux.map((l) => ({ type: 'Feature' as const, properties: { id: l.id }, geometry: { type: 'Point' as const, coordinates: [l.longitude, l.latitude] } })) })

  function montrer(proprietes: { id?: unknown }[]) {
    const ids = new Set(proprietes.map((p) => p.id))
    const points = lieux.filter((l) => ids.has(l.id))
    if (points.length) onzone(zoneDe(points))
  }

  $effect(() => {
    const d = donnees()
    ;(carte?.getSource('pel-lieux') as GeoJSONSource | undefined)?.setData(d)
  })

  async function demarrer() {
    try {
      const [module, worker, base] = await Promise.all([import('maplibre-gl'), import('maplibre-gl/dist/maplibre-gl-csp-worker.js?url'), lireStyle(), import('maplibre-gl/dist/maplibre-gl.css')])
      if (fini || !conteneur) return
      const m = ('Map' in module && module.Map ? module : (module as unknown as { default: typeof import('maplibre-gl') }).default)
      m.setWorkerUrl(worker.default)
      const sombre = varianteDeTheme(document.documentElement.dataset.theme, matchMedia('(prefers-color-scheme: dark)').matches)
      const cadre = bornes(lieux.map((l) => ({ lat: l.latitude, lon: l.longitude }))) ?? FRANCE
      const c = new m.Map({ container: conteneur, style: styleIgn(base, sombre), ...(camera ?? { bounds: cadre, fitBoundsOptions: { padding: 60, maxZoom: 13 } }), attributionControl: false, dragRotate: false, pitchWithRotate: false, touchPitch: false })
      c.touchZoomRotate.disableRotation()
      c.addControl(new m.AttributionControl({ compact: true, customAttribution: 'Noms de lieux : GeoNames' }), 'bottom-right')
      c.on('moveend', () => (camera = { center: c.getCenter().toArray(), zoom: c.getZoom() }))
      c.on('style.load', () => {
        const style = getComputedStyle(document.documentElement)
        const [rose, encre, papier] = ['--rose', '--encre', '--papier'].map((v) => style.getPropertyValue(v).trim())
        c.addSource('pel-lieux', { type: 'geojson', data: donnees(), cluster: true, clusterRadius: 48 })
        c.addLayer({ id: 'pel-groupes', type: 'circle', source: 'pel-lieux', filter: ['has', 'point_count'], paint: { 'circle-color': rose, 'circle-radius': ['step', ['get', 'point_count'], 16, 10, 20, 100, 26, 1000, 32], 'circle-stroke-width': 3, 'circle-stroke-color': papier } })
        c.addLayer({ id: 'pel-nombres', type: 'symbol', source: 'pel-lieux', filter: ['has', 'point_count'], layout: { 'text-field': ['get', 'point_count_abbreviated'], 'text-size': 13, 'text-font': ['Source Sans Pro Bold'] }, paint: { 'text-color': encre } })
        c.addLayer({ id: 'pel-points', type: 'circle', source: 'pel-lieux', filter: ['!', ['has', 'point_count']], paint: { 'circle-color': rose, 'circle-radius': 8, 'circle-stroke-width': 2, 'circle-stroke-color': papier } })
      })
      c.on('click', 'pel-groupes', async (e) => {
        const p = e.features?.[0]?.properties
        if (!p) return
        montrer((await (c.getSource('pel-lieux') as GeoJSONSource).getClusterLeaves(p.cluster_id, p.point_count, 0)).map((f) => f.properties ?? {}))
      })
      c.on('click', 'pel-points', (e) => montrer((e.features ?? []).map((f) => f.properties)))
      for (const couche of ['pel-groupes', 'pel-points']) {
        c.on('mouseenter', couche, () => (c.getCanvas().style.cursor = 'pointer'))
        c.on('mouseleave', couche, () => (c.getCanvas().style.cursor = ''))
      }
      c.on('sourcedata', (e) => { if (e.tile && e.sourceId !== 'pel-lieux') { vue = true; panne = false } })
      c.on('error', (e) => {
        console.error('[pellicule] carte', e.error)
        if (!vue) panne = true
      })
      carte = c
    } catch (e) {
      console.error('[pellicule] carte', e)
      panne = true
    }
  }

  async function recharger() {
    carte?.remove()
    carte = null
    await demarrer()
    const c = carte as CarteML | null
    if (c) await new Promise<void>((r) => { c.once('idle', () => r()); setTimeout(r, 8000) })
  }

  onMount(() => {
    void demarrer()
    return () => { fini = true; carte?.remove(); carte = null }
  })
</script>

<div class="pel-carte">
  <div class="pel-carte-fond" bind:this={conteneur} role="region" aria-label="Carte des photos"></div>
  {#if panne}<div class="pel-carte-panne"><Attente erreur="Le fond de carte ne répond pas. Tes photos restent là, dans l’onglet Photos." reessayer={recharger} /></div>{/if}
</div>
