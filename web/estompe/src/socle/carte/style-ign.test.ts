import type { StyleSpecification } from 'maplibre-gl'
import { describe, expect, it } from 'vitest'
import brut from '../../../public/voyages/plan-ign.json?raw'
import { assombrirCouleur, COULEURS, routier, styleIgn, urlsDuStyle, varianteDeTheme } from './style-ign'

const base = JSON.parse(brut) as StyleSpecification
type Couche = { id: string; type: string; minzoom?: number; paint?: Record<string, unknown>; layout?: Record<string, unknown> }
const couches = (s: StyleSpecification) => s.layers as unknown as Couche[]
const couche = (s: StyleSpecification, id: string) => couches(s).find((c) => c.id === id)
const largeurMax = (c?: Couche) => { const l = c?.paint?.['line-width']; return Array.isArray(l) ? Math.max(...l.slice(3).filter((_, i) => i % 2).map(Number)) : Number(l) }
const INTERIEUR_A = 'Routier a niveau - filet interieur - autoroute'
const EXTERIEUR_A = 'Routier a niveau - filet extérieur - autoroute'
const INTERIEUR_N = 'Routier a niveau - filet interieur - route principale'

describe('carte Plan IGN (C2)', () => {
  it('ne charge que data.geopf.fr, sans OSM ni Google, dans tous les fonds et thèmes', () => {
    for (const variante of ['clair', 'sombre'] as const) for (const fond of ['plan', 'topo', 'photo'] as const) {
      const urls = urlsDuStyle(styleIgn(base, variante, fond))
      expect(urls.length).toBeGreaterThan(2)
      for (const u of urls) {
        expect(new URL(u.replace(/[{}]/g, '')).host).toBe('data.geopf.fr')
        expect(u).not.toMatch(/openstreetmap|osm\.org|tile\.osm|google/i)
      }
    }
  })

  it('assombrit le fond sans toucher aux sources', () => {
    const clair = styleIgn(base, 'clair')
    const sombre = styleIgn(base, 'sombre')
    expect(couche(clair, 'bckgrd')?.paint?.['fill-color']).toBe(COULEURS.fond)
    expect(couche(sombre, 'bckgrd')?.paint?.['fill-color']).not.toBe(COULEURS.fond)
    expect(sombre.sources).toEqual(clair.sources)
    expect(couches(sombre).map((c) => c.id)).toEqual(couches(clair).map((c) => c.id))
    expect(assombrirCouleur('#ffffff', 'surface')).not.toBe('#ffffff')
    expect(base.layers.find((c) => c.id === 'bckgrd')).toBeDefined()
  })

  it('suit le thème d’Estompe et du système', () => {
    expect(varianteDeTheme('light', true)).toBe('clair')
    expect(varianteDeTheme('sepia', true)).toBe('clair')
    expect(varianteDeTheme('dark', false)).toBe('sombre')
    expect(varianteDeTheme('nuit', false)).toBe('sombre')
    expect(varianteDeTheme('oled', false)).toBe('sombre')
    expect(varianteDeTheme('auto', true)).toBe('sombre')
    expect(varianteDeTheme(null, false)).toBe('clair')
  })

  it('met en avant autoroutes et nationales pour la voiture', () => {
    const s = routier(base)
    for (const id of [INTERIEUR_A, EXTERIEUR_A, INTERIEUR_N, 'toponyme numéro de route - autoroute']) expect(couche(s, id), id).toBeDefined()
    expect(couche(s, INTERIEUR_A)?.paint?.['line-color']).toBe(COULEURS.autoroute)
    expect(couche(s, EXTERIEUR_A)?.paint?.['line-color']).toBe(COULEURS.autorouteBord)
    expect(couche(s, INTERIEUR_N)?.paint?.['line-color']).toBe(COULEURS.nationale)
    expect(largeurMax(couche(s, INTERIEUR_A))).toBeGreaterThan(largeurMax(couche(base, INTERIEUR_A)))
    expect(largeurMax(couche(s, INTERIEUR_A))).toBeGreaterThan(largeurMax(couche(s, INTERIEUR_N)))
    expect(couche(s, 'toponyme numéro de route - autoroute')?.paint?.['text-halo-color']).toBe(COULEURS.autorouteBord)
    expect(couches(s).map((c) => c.id)).toEqual(couches(base).map((c) => c.id))
    expect(s.sources).toEqual(base.sources)
  })

  it('ajoute l’estompage en Topo et la photo aérienne en Photo, sous les routes', () => {
    const topo = couches(styleIgn(base, 'clair', 'topo'))
    const i = topo.findIndex((c) => c.id === 'voy-ombrage')
    expect(i).toBeGreaterThan(-1)
    expect(i).toBeLessThan(topo.findIndex((c) => c.id === INTERIEUR_A))
    const photo = couches(styleIgn(base, 'sombre', 'photo'))
    expect(photo.findIndex((c) => c.id === 'voy-ortho')).toBe(photo.findIndex((c) => c.id === 'bckgrd') + 1)
    expect(photo.filter((c) => c.type === 'fill').every((c) => c.layout?.visibility === 'none')).toBe(true)
  })
})
