<script lang="ts" module>
  import type { StyleSpecification } from 'maplibre-gl'
  import { lireStyle, styleIgn, varianteDeTheme, type Fond, type Variante } from './style-ign'

  let base: Promise<StyleSpecification> | null = null
  const chargerBase = () => (base ??= lireStyle().catch((e) => { base = null; throw e }))

  export type GenreMarqueur = 'depart' | 'arret' | 'passage' | 'nuit' | 'destination' | 'pause' | 'plein' | 'pose'
  export interface Marqueur { id: string; lat: number; lon: number; genre: GenreMarqueur; nom: string }
  export interface HotelCarte { id: string; lat: number; lon: number; nom: string; numero: number }
  export interface TraceCarte { geometrie: string; actif: boolean }
</script>

<script lang="ts">
  import { Attente, ctx, type MenuItem } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import type { GeoJSONSource, Map as CarteML, Marker } from 'maplibre-gl'
  import { decoderPolyline6 } from './polyline'
  import { bornes, cercle as cercleGeo, FRANCE, ligne, placeLibre, type Collection, type Entite } from './geo'
  import type { Position } from './api'

  let { traces = [], marqueurs = [], hotels = [], hotelChoisi = '', cercle = null, fond = 'plan', pose = false, onclic, onhotel, onmarqueur, menu, label = 'Carte du voyage' }: {
    traces?: TraceCarte[]
    marqueurs?: Marqueur[]
    hotels?: HotelCarte[]
    hotelChoisi?: string
    cercle?: (Position & { rayon_km: number }) | null
    fond?: Fond
    pose?: boolean
    onclic?: (p: Position) => void
    onhotel?: (id: string) => void
    onmarqueur?: (id: string) => void
    menu?: (p: Position) => MenuItem[]
    label?: string
  } = $props()

  let conteneur = $state<HTMLDivElement>()
  let carte = $state.raw<CarteML | null>(null)
  let pret = $state(false)
  let panne = $state(false)
  let tuileVue = $state(false)
  let variante = $state(varianteDeTheme(typeof document === 'undefined' ? null : document.documentElement.dataset.theme, typeof matchMedia === 'function' && matchMedia('(prefers-color-scheme: dark)').matches))
  let styleBase: StyleSpecification | null = null
  let dom: Marker[] = []
  let aCadrer: Position[] = []
  let ml: typeof import('maplibre-gl') | null = null
  let appui = { x: 0, y: 0 }

  const point = (p: { lat: number; lng: number }): Position => ({ lat: Math.round(p.lat * 1e6) / 1e6, lon: Math.round(p.lng * 1e6) / 1e6 })
  const viser = (e: PointerEvent | MouseEvent) => (appui = { x: e.clientX, y: e.clientY })
  function entrees(): MenuItem[] {
    if (!menu || !carte || !conteneur) return []
    const r = conteneur.getBoundingClientRect()
    return menu(point(carte.unproject([appui.x - r.left, appui.y - r.top])))
  }

  const jeton = (nom: string, defaut: string) => (getComputedStyle(document.documentElement).getPropertyValue(nom).trim() || defaut)

  const collection = (features: Entite[]): Collection => ({ type: 'FeatureCollection', features })
  const lignes = () => collection(traces.map((t, i) => ligne(decoderPolyline6(t.geometrie), { actif: t.actif, i })))
  const zone = () => collection(cercle ? [cercleGeo(cercle, cercle.rayon_km)] : [])

  function poserCouches() {
    const c = carte
    if (!c) return
    const rose = jeton('--rose-fonce', '#d0688a')
    const bord = jeton('--surface', '#ffffff')
    const trace = variante === 'sombre' ? '#5ea8ff' : '#1463d6'
    c.addSource('voy-traces', { type: 'geojson', data: lignes() })
    c.addSource('voy-zone', { type: 'geojson', data: zone() })
    c.addLayer({ id: 'voy-zone-fond', type: 'fill', source: 'voy-zone', paint: { 'fill-color': rose, 'fill-opacity': 0.16 } })
    c.addLayer({ id: 'voy-zone-bord', type: 'line', source: 'voy-zone', paint: { 'line-color': rose, 'line-width': 2, 'line-dasharray': [3, 3] } })
    c.addLayer({ id: 'voy-autres', type: 'line', source: 'voy-traces', filter: ['!', ['get', 'actif']], layout: { 'line-cap': 'round', 'line-join': 'round' }, paint: { 'line-color': trace, 'line-width': 4, 'line-opacity': 0.7, 'line-dasharray': [0.3, 2.2] } })
    c.addLayer({ id: 'voy-trace-bord', type: 'line', source: 'voy-traces', filter: ['get', 'actif'], layout: { 'line-cap': 'round', 'line-join': 'round' }, paint: { 'line-color': bord, 'line-width': 12 } })
    c.addLayer({ id: 'voy-trace', type: 'line', source: 'voy-traces', filter: ['get', 'actif'], layout: { 'line-cap': 'round', 'line-join': 'round' }, paint: { 'line-color': trace, 'line-width': 6.5 } })
    pret = true
  }

  function construire(): StyleSpecification | null {
    return styleBase ? styleIgn(styleBase, variante, fond) : null
  }

  let fondApplique: Fond | '' = ''
  let varianteAppliquee: Variante | '' = ''
  $effect(() => {
    const f = fond
    const v = variante
    if (!carte || !styleBase || (f === fondApplique && v === varianteAppliquee)) return
    fondApplique = f
    varianteAppliquee = v
    pret = false
    carte.setStyle(construire()!, { diff: false })
  })

  $effect(() => {
    const t = lignes()
    const z = zone()
    if (!carte || !pret) return
    ;(carte.getSource('voy-traces') as GeoJSONSource | undefined)?.setData(t)
    ;(carte.getSource('voy-zone') as GeoJSONSource | undefined)?.setData(z)
  })

  function pastille(classe: string, texte: string, aria: string, action?: () => void, presse?: boolean): HTMLElement {
    const el = document.createElement(action ? 'button' : 'span')
    el.className = `voy-pin ${classe}`
    el.textContent = texte
    if (action) {
      const b = el as HTMLButtonElement
      b.type = 'button'
      b.setAttribute('aria-label', aria)
      if (presse !== undefined) b.setAttribute('aria-pressed', String(presse))
      b.addEventListener('click', (e) => { e.stopPropagation(); action() })
    } else {
      el.setAttribute('role', 'img')
      el.setAttribute('aria-label', aria)
    }
    el.title = aria
    return el
  }

  const NOMS: Record<GenreMarqueur, string> = { depart: 'Départ', arret: 'Arrêt', passage: 'Passage', nuit: 'Nuit', destination: 'Arrivée', pause: 'Pause', plein: 'Plein conseillé', pose: 'Point posé' }

  $effect(() => {
    const ms = marqueurs
    const hs = hotels
    const choisi = hotelChoisi
    if (!carte || !ml) return
    for (const m of dom) m.remove()
    dom = []
    for (const m of ms) {
      const action = onmarqueur && !['pause', 'plein', 'pose'].includes(m.genre) ? () => onmarqueur?.(m.id) : undefined
      const el = pastille(`voy-pin--${m.genre}`, m.genre === 'plein' ? 'P' : '', `${NOMS[m.genre]} · ${m.nom}`, action)
      dom.push(new ml.Marker({ element: el }).setLngLat([m.lon, m.lat]).addTo(carte))
    }
    for (const h of hs) {
      const el = pastille('voy-pin--hotel', String(h.numero), `Hébergement ${h.numero} : ${h.nom}`, onhotel ? () => onhotel?.(h.id) : undefined, h.id === choisi)
      dom.push(new ml.Marker({ element: el }).setLngLat([h.lon, h.lat]).addTo(carte))
    }
  })

  $effect(() => {
    if (carte) carte.getCanvas().style.cursor = pose ? 'crosshair' : ''
  })

  export function zoomer(sens: 1 | -1) {
    if (sens > 0) carte?.zoomIn()
    else carte?.zoomOut()
  }

  export function cadrer(points: Position[]) {
    const b = bornes(points)
    if (!b) return
    if (!carte || !conteneur) { aCadrer = points; return }
    const boite = (classe: string) => conteneur?.parentElement?.querySelector(`:scope > .${classe}`)?.getBoundingClientRect()
    const p = placeLibre(conteneur.getBoundingClientRect(), { panneau: boite('voy-panneau'), ruban: boite('voy-ruban'), outils: boite('voy-outils'), zoom: boite('voy-zoom') })
    const duration = aCadrer.length ? 0 : 600
    if (b[0][0] === b[1][0] && b[0][1] === b[1][1]) carte.easeTo({ center: b[0], zoom: 11, offset: [(p.left - p.right) / 2, (p.top - p.bottom) / 2], duration })
    else carte.fitBounds(b, { padding: p, maxZoom: 13, duration })
  }

  let fini = false
  async function demarrer() {
    try {
      const [module, worker, style] = await Promise.all([import('maplibre-gl'), import('maplibre-gl/dist/maplibre-gl-csp-worker.js?url'), chargerBase(), import('maplibre-gl/dist/maplibre-gl.css')])
      if (fini || !conteneur) return
      const m = (('Map' in module && module.Map) ? module : (module as unknown as { default: typeof import('maplibre-gl') }).default)
      m.setWorkerUrl(worker.default)
      ml = m
      styleBase = style
      fondApplique = fond
      varianteAppliquee = variante
      const c = new m.Map({ container: conteneur, style: construire()!, bounds: FRANCE, maxBounds: [[-60, 5], [70, 72]], attributionControl: false, locale: { 'AttributionControl.ToggleAttribution': 'Sources de la carte', 'Map.Title': 'Carte', 'Marker.Title': 'Repère' }, dragRotate: false, pitchWithRotate: false, touchPitch: false })
      c.touchZoomRotate.disableRotation()
      c.addControl(new m.AttributionControl({ compact: true, customAttribution: 'itinéraire Valhalla, données © contributeurs OpenStreetMap' }), 'bottom-right')
      c.addControl(new m.ScaleControl({ unit: 'metric' }), 'bottom-left')
      const credits = conteneur.querySelector('.maplibregl-compact-show')
      credits?.classList.remove('maplibregl-compact-show')
      credits?.removeAttribute('open')
      c.on('style.load', poserCouches)
      c.on('click', (e) => onclic?.(point(e.lngLat)))
      c.on('sourcedata', (e) => { if (e.tile && !e.sourceId.startsWith('voy-')) { tuileVue = true; panne = false } })
      c.on('error', (e) => {
        console.error('[voyages] carte', e.error)
        if (!tuileVue) panne = true
      })
      carte = c
      cadrer(aCadrer)
      aCadrer = []
    } catch (e) {
      console.error('[voyages] carte', e)
      panne = true
    }
  }

  async function recharger() {
    if (carte) {
      pret = false
      carte.setStyle(construire()!, { diff: false })
    } else await demarrer()
    const c = carte as CarteML | null
    if (c) await new Promise<void>((r) => { c.once('idle', () => r()); setTimeout(r, 8000) })
  }

  onMount(() => {
    const mq = typeof matchMedia === 'function' ? matchMedia('(prefers-color-scheme: dark)') : null
    const systeme = () => (variante = varianteDeTheme(document.documentElement.dataset.theme, mq?.matches ?? false))
    const observateur = new MutationObserver(systeme)
    observateur.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] })
    mq?.addEventListener('change', systeme)
    void demarrer()
    return () => {
      fini = true
      observateur.disconnect()
      mq?.removeEventListener('change', systeme)
      for (const m of dom) m.remove()
      carte?.remove()
      carte = null
    }
  })
</script>

<div class="voy-carte" bind:this={conteneur} role="region" aria-label={label} use:ctx={entrees} onpointerdowncapture={viser} oncontextmenucapture={viser}></div>
{#if panne}
  <div class="voy-carte-panne"><Attente erreur="Le fond de carte ne répond pas. Tes étapes, tes horaires et tes coûts restent là." reessayer={recharger} /></div>
{/if}
