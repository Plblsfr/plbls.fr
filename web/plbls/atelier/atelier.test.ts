import { describe, expect, it } from 'vitest'
import { CLASSES } from '../../../packages/ui-svelte/doc/classes'
import { ESPACES } from '../src/lib/espaces'
import { BLOCS } from './catalogue.js'
import { PAGES } from './pages.js'

const composants = Object.keys(import.meta.glob('../../../packages/ui-svelte/src/composants/*.svelte')).map((f) => f.replace(/^.*\/|\.svelte$/g, ''))
const SANS_BLOC = ['v-anim-monte', 'v-voile']

describe('blocs de l’Atelier', () => {
  it('chaque composant de plbls UI est proposé', () => {
    expect(composants.length).toBeGreaterThan(15)
    expect(composants.filter((nom) => !BLOCS.some((b) => b.comp === nom)), 'à ajouter dans atelier/catalogue.js').toEqual([])
  })

  it('chaque classe sans composant est proposée', () => {
    const html = BLOCS.map((b) => b.html).join('\n')
    const absentes = CLASSES.filter((c) => !c.preferer && !c.nom.split(' · ').some((n) => html.includes(n))).map((c) => c.nom.split(' · ')[0])
    expect(absentes.filter((n) => !SANS_BLOC.includes(n)), 'à ajouter dans atelier/catalogue.js').toEqual([])
  })
})

describe('pages de l’Atelier', () => {
  it('chaque espace de Plbls a au moins une page', () => {
    const adresses = PAGES.flatMap((g) => g.pages.map((p) => p.h)).join('\n')
    const debuts: Record<string, string> = { films: 'films', sablier: 'stats' }
    const absents = Object.keys(ESPACES).filter((e) => e !== 'atelier').filter((e) => !adresses.includes(`#/${debuts[e] ?? e}`))
    expect(absents, 'à ajouter dans atelier/pages.js').toEqual([])
  })
})
