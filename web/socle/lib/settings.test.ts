import { describe, expect, it } from 'vitest'
import { searchSettings, SETTINGS_TABS } from './settings.svelte'

const TITRE = /(?:class="[^"]*\bp-sec\b[^"]*"[^>]*|<label class="p-grow"[^>]*|<label for="[^"]*"[^>]*|<Interrupteur\b(?:=>|[^>])*|<strong)>\s*(?:<strong>)?([^<{(:«]+)/g
const pages = import.meta.glob<string>(['../../{plbls/src,apps/estompe}/components/{Settings,Camera}*.svelte', '../../plbls/src/components/nouveautes/Settings*.svelte', '../../apps/estompe/blocks/*/Settings*.svelte', '../../../apps/estompe/*/src/{Settings*,*Settings}.svelte'], { query: '?raw', import: 'default', eager: true })
const plateformes = import.meta.glob<string>('../../../apps/estompe/*/src/{platform,replay.svelte}.ts', { query: '?raw', import: 'default', eager: true })

describe('recherche dans les paramètres', () => {
  it('montre tous les onglets sans recherche', () => {
    expect(searchSettings('  ').map((t) => t.id)).toEqual(SETTINGS_TABS.map((t) => t.id))
  })
  it('trouve un onglet par son nom ou par un réglage, sans tenir compte des accents ni de la casse', () => {
    expect(searchSettings('debogage').map((t) => t.id)).toEqual(['debug'])
    const r = searchSettings('THEME')
    expect(r.map((t) => t.id)).toEqual(['appearance'])
    expect(r[0].hits).toEqual(['Thème'])
    expect(searchSettings('ne pas déranger').map((t) => t.id)).toEqual(['notifications', 'sons'])
    expect(searchSettings('casque coupé').map((t) => t.id)).toEqual(['sons'])
  })
  it('liste les onglets de chaque réglage trouvé', () => {
    expect(searchSettings('camera').map((t) => t.id)).toEqual(['voice'])
    expect(searchSettings('micro').find((t) => t.id === 'voice')?.hits).toContain('Volume du micro')
  })
  it('mène au compte pour le mot de passe, l’e-mail et le pseudo', () => {
    for (const mot of ['mot de passe', 'e-mail', 'pseudo']) expect(searchSettings(mot).map((t) => t.id)).toContain('account')
  })
  it('ne renvoie rien quand rien ne correspond', () => {
    expect(searchSettings('zzz')).toEqual([])
  })
  it.each(Object.entries(pages))('trouve chaque titre affiché par %s', (fichier, source) => {
    const app = fichier.match(/apps\/estompe\/(\w+)\/src\//)?.[1]
    const titres = [...source.matchAll(TITRE)].map((m) => m[1].trim()).filter((t) => /^\p{Lu}/u.test(t))
    const plateforme = Object.entries(plateformes).filter(([f]) => !app || f.includes(`/${app}/`)).map(([, s]) => s).join('\n')
    const manquants = titres.filter((t) => !searchSettings(t).length && !plateforme.includes(t.split(',')[0]))
    expect(manquants).toEqual([])
  })
  it('lit bien les titres des pages', () => {
    const lus = Object.values(pages).flatMap((s) => [...s.matchAll(TITRE)])
    expect(lus.length).toBeGreaterThan(50)
  })
  it('trouve un réglage par un mot proche, titres exacts d’abord', () => {
    expect(searchSettings('sourdine').find((t) => t.id === 'sons')?.hits).toEqual(['Micro coupé', 'Casque coupé'])
    expect(searchSettings('photo').find((t) => t.id === 'account')?.hits).toEqual(['Photo', 'Ta photo sur chaque serveur'])
  })
  it('ajoute les réglages de l’appareil', () => {
    expect(searchSettings('overlay')).toEqual([])
    expect(searchSettings('overlay', [], { voice: ['Overlay des participants'] })[0]).toEqual({ id: 'voice', label: 'Voix et vidéo', hits: ['Overlay des participants'] })
  })
})
