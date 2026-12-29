import { describe, expect, it } from 'vitest'

const DETACHES = ['entracte', 'escale', 'pellicule', 'sablier', 'tirelire']
const A_DETACHER = ['atelier', 'ia', 'signalements']
const INSCRIPTION = 'services.ts'
const SOCLE = [
  'components/CodeQr.svelte', 'components/Entete.svelte', 'components/Lecteur.svelte', 'components/LiensLegaux.svelte', 'components/Partager.svelte', 'components/PersonneCompte.svelte', 'components/ServiceNav.svelte',
  'lib/auth.ts', 'lib/config.ts', 'lib/debuglog.svelte.ts', 'lib/enregistrement.ts', 'lib/entete.svelte.ts', 'lib/format.ts', 'lib/historique.ts', 'lib/infobulle.ts', 'lib/lastview.ts', 'lib/lecteur.ts', 'lib/lecture.svelte.ts', 'lib/partage.ts', 'lib/place.svelte.ts',
  'lib/platform.ts', 'lib/prefs.svelte.ts', 'lib/rail.ts', 'lib/recherche.svelte.ts', 'lib/reseau.ts', 'lib/retour.ts', 'lib/route.svelte.ts', 'lib/services.ts', 'lib/sons-catalogue.ts', 'lib/telechargements.svelte.ts', 'lib/tiroirtactile.ts', 'lib/ui.ts', 'lib/viewport.ts', 'lib/visible.ts',
]

const IMPORT = /\b(?:(?:import|export)\s+(type\s)?[^'"`;]*?\bfrom\s*|import\s*\(?\s*)['"](\.[^'"]+)['"]/g

function importsDe(chemin: string, texte: string) {
  return [...texte.matchAll(IMPORT)].map((m) => {
    const parts = chemin.split('/').slice(0, -1)
    for (const p of m[2].replace(/\?.*$/, '').split('/')) {
      if (p === '..' && parts.length && parts.at(-1) !== '..') parts.pop()
      else if (p !== '.') parts.push(p)
    }
    return { cible: parts.join('/'), type: !!m[1] }
  })
}

const dansSocle = (f: string) => f.endsWith('.css') || f.startsWith('socle/') || f.startsWith('vendor/') || SOCLE.some((s) => s === f || s.replace(/\.ts$/, '') === f)
const serviceDe = (f: string) => /^sections\/([^/]+)/.exec(f)?.[1]
const exterieur = (f: string) => f.startsWith('../')

function infractions(fichiers: Record<string, string>): string[] {
  return Object.entries(fichiers).flatMap(([f, texte]) => importsDe(f, texte).flatMap(({ cible, type }) => {
    const [de, vers] = [serviceDe(f), serviceDe(cible)]
    if (dansSocle(f) && !type && !exterieur(cible) && !dansSocle(cible)) return [`le socle dépend du reste : ${f} importe ${cible}`]
    if (de && DETACHES.includes(de) && vers !== de && !exterieur(cible) && !dansSocle(cible)) return [`${de} sort du socle : ${f} importe ${cible}`]
    if (vers && DETACHES.includes(vers) && de !== vers && f !== INSCRIPTION) return [`${vers} est utilisé hors de son dossier : ${f} importe ${cible}`]
    return []
  }))
}

const lus = import.meta.glob<string>(['../**/*.{ts,svelte}', '!../vendor/**', '!../**/*.test.ts', '../../../../apps/estompe/*/src/**/*.{ts,svelte}'], { query: '?raw', import: 'default', eager: true })
const fichiers = Object.fromEntries(Object.entries(lus).map(([f, t]) => [f.startsWith('./') ? `socle/${f.slice(2)}` : f.replace(/^\.\.\//, ''), t]))

describe('règle du socle', () => {
  it('un service utilise le socle, jamais l’inverse, et jamais un autre service', () => {
    expect(Object.keys(fichiers).length).toBeGreaterThan(300)
    expect(infractions(fichiers)).toEqual([])
  })

  it('la liste du socle ne cite que des fichiers qui existent', () => {
    expect(SOCLE.filter((f) => !(f in fichiers))).toEqual([])
  })

  it('un nouveau service naît détaché', () => {
    const dossiers = new Set(Object.keys(fichiers).map(serviceDe).filter((s) => !!s))
    expect([...dossiers].sort()).toEqual([...DETACHES, ...A_DETACHER].sort())
  })

  it('repère chaque entorse', () => {
    const fautes = (f: string, t: string) => infractions({ [f]: t }).length
    expect(fautes('socle/registre.ts', "import { app } from '../lib/store.svelte'")).toBe(1)
    expect(fautes('lib/ui.ts', "import { tirelire } from '../sections/tirelire/tirelire.svelte'")).toBe(1)
    expect(fautes('lib/platform.ts', "import type { Shot } from '../sections/signalements/report'")).toBe(0)
    expect(fautes('sections/pellicule/api.ts', "import type { Voyage } from '../escale/api'")).toBe(1)
    expect(fautes('sections/pellicule/api.ts', "import { app } from '../../lib/store.svelte'\nimport { requestAt } from '../../socle/http'\nimport './vues'")).toBe(1)
    expect(fautes('views/Shell.svelte', "const p = () => import('../sections/pellicule/PelliculeSpace.svelte')")).toBe(1)
    expect(fautes('lib/api.ts', "export * from '../sections/pellicule/api'")).toBe(1)
    expect(fautes('services.ts', "import { servicePellicule } from './sections/pellicule/service'")).toBe(0)
  })
})
