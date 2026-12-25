<script lang="ts">
  import { onMount } from 'svelte'
  import type { GeoJSONSource, Map as CarteML, StyleSpecification } from 'maplibre-gl'
  import { bornes, FRANCE } from '../escale/geo'
  import { STYLE_URL, styleIgn, varianteDeTheme } from '../escale/style-ign'
  import type { Lieu } from './api'

  let { lieux, onouvrir }: { lieux: Lieu[]; onouvrir: (id: string) => void } = $props()

  let conteneur = $state<HTMLDivElement>()
  let carte = $state.raw<CarteML | null>(null)
  let erreur = $state('')

  const donnees = () => ({ type: 'FeatureCollection' as const, features: lieux.map((l) => ({ type: 'Feature' as const, properties: { id: l.id }, geometry: { type: 'Point' as const, coordinates: [l.longitude, l.latitude] } })) })

  $effect(() => {
    const d = donnees()
    ;(carte?.getSource('pel-lieux') as GeoJSONSource | undefined)?.setData(d)
  })

  onMount(() => {
    let fini = false
    void (async () => {
      try {
        const [module, worker, base] = await Promise.all([import('maplibre-gl'), import('maplibre-gl/dist/maplibre-gl-csp-worker.js?url'), fetch(STYLE_URL).then((r) => { if (!r.ok) throw new Error(`style ${r.status}`); return r.json() as Promise<StyleSpecification> }), import('maplibre-gl/dist/maplibre-gl.css')])
        if (fini || !conteneur) return
        const m = ('Map' in module && module.Map ? module : (module as unknown as { default: typeof import('maplibre-gl') }).default)
        m.setWorkerUrl(worker.default)
        const sombre = varianteDeTheme(document.documentElement.dataset.theme, matchMedia('(prefers-color-scheme: dark)').matches)
        const cadre = bornes(lieux.map((l) => ({ lat: l.latitude, lon: l.longitude }))) ?? FRANCE
        const c = new m.Map({ container: conteneur, style: styleIgn(base, sombre), bounds: cadre, fitBoundsOptions: { padding: 60, maxZoom: 13 }, attributionControl: false, dragRotate: false, pitchWithRotate: false, touchPitch: false })
        c.touchZoomRotate.disableRotation()
        c.addControl(new m.AttributionControl({ compact: true }), 'bottom-right')
        c.on('style.load', () => {
          const style = getComputedStyle(document.documentElement)
          const [rose, encre, papier] = ['--rose', '--encre', '--papier'].map((v) => style.getPropertyValue(v).trim())
          c.addSource('pel-lieux', { type: 'geojson', data: donnees(), cluster: true, clusterRadius: 48 })
          c.addLayer({ id: 'pel-groupes', type: 'circle', source: 'pel-lieux', filter: ['has', 'point_count'], paint: { 'circle-color': rose, 'circle-radius': ['step', ['get', 'point_count'], 16, 10, 20, 100, 26, 1000, 32], 'circle-stroke-width': 3, 'circle-stroke-color': papier } })
          c.addLayer({ id: 'pel-nombres', type: 'symbol', source: 'pel-lieux', filter: ['has', 'point_count'], layout: { 'text-field': ['get', 'point_count_abbreviated'], 'text-size': 13, 'text-font': ['Source Sans Pro Bold'] }, paint: { 'text-color': encre } })
          c.addLayer({ id: 'pel-points', type: 'circle', source: 'pel-lieux', filter: ['!', ['has', 'point_count']], paint: { 'circle-color': rose, 'circle-radius': 8, 'circle-stroke-width': 2, 'circle-stroke-color': papier } })
        })
        c.on('click', 'pel-groupes', async (e) => {
          const f = e.features?.[0]
          if (!f) return
          const z = await (c.getSource('pel-lieux') as GeoJSONSource).getClusterExpansionZoom(f.properties.cluster_id)
          c.easeTo({ center: (f.geometry as GeoJSON.Point).coordinates as [number, number], zoom: z })
        })
        c.on('click', 'pel-points', (e) => { const id = e.features?.[0]?.properties.id; if (id) onouvrir(id) })
        for (const couche of ['pel-groupes', 'pel-points']) {
          c.on('mouseenter', couche, () => (c.getCanvas().style.cursor = 'pointer'))
          c.on('mouseleave', couche, () => (c.getCanvas().style.cursor = ''))
        }
        c.on('error', (e) => { if (!c.loaded()) erreur = e.error?.message ?? 'Carte indisponible.' })
        carte = c
      } catch (e) {
        erreur = e instanceof Error ? e.message : 'Carte indisponible.'
      }
    })()
    return () => { fini = true; carte?.remove(); carte = null }
  })
</script>

<div class="pel-carte" bind:this={conteneur} role="region" aria-label="Carte des photos">
  {#if erreur}<p class="pel-carte-erreur" role="status">La carte ne s’affiche pas ({erreur}).</p>{/if}
</div>
