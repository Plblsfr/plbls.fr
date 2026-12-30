import { describe, expect, it } from 'vitest'

const DETACHES = ['entracte', 'pellicule', 'stats', 'tirelire', 'voyages']
const LIES = { estompe: [] as string[], ia: ['estompe'] }
const INSCRIPTION = 'plbls/src/services.ts'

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

const zoneDe = (f: string) => /^apps\/([^/]+)/.exec(f)?.[1] ?? /^(socle|plbls)\//.exec(f)?.[1]
const estDetache = (zone?: string) => !!zone && DETACHES.includes(zone)

function infractions(fichiers: Record<string, string>): string[] {
  return Object.entries(fichiers).flatMap(([f, texte]) => importsDe(f, texte).flatMap(({ cible, type }) => {
    const [de, vers] = [zoneDe(f), zoneDe(cible)]
    if (!vers || cible.endsWith('.css') || de === vers || vers === 'socle' || f === INSCRIPTION) return []
    if (de === 'socle') return type && !estDetache(vers) ? [] : [`le socle dépend du reste : ${f} importe ${cible}`]
    if (estDetache(vers)) return [`${vers} est utilisé hors de son dossier : ${f} importe ${cible}`]
    if (estDetache(de)) return [`${de} sort du socle : ${f} importe ${cible}`]
    if (de && de in LIES && !LIES[de as keyof typeof LIES].includes(vers)) return [`${de} dépend de ce qui l'entoure : ${f} importe ${cible}`]
    return []
  }))
}

const web = import.meta.glob<string>(['../../{plbls/src,plbls/plateforme,socle,apps}/**/*.{ts,svelte}', '!../../socle/vendor/**', '!../../apps/*/solo/**', '!../../**/*.test.ts'], { query: '?raw', import: 'default', eager: true })
const natif = import.meta.glob<string>('../../../apps/estompe/*/src/**/*.{ts,svelte}', { query: '?raw', import: 'default', eager: true })
const fichiers: Record<string, string> = {
  ...Object.fromEntries(Object.entries(web).map(([f, t]) => [f.startsWith('./') ? `plbls/src/${f.slice(2)}` : f.startsWith('../../') ? f.slice(6) : `plbls/${f.slice(3)}`, t])),
  ...Object.fromEntries(Object.entries(natif).map(([f, t]) => [f.slice(6), t.replaceAll(/(['"])((?:\.\.\/)+)web\//g, '$1$2')])),
}

describe('règle du socle', () => {
  it('Plbls réunit les applications, une application utilise le socle, jamais l’inverse', () => {
    expect(Object.keys(fichiers).length).toBeGreaterThan(300)
    expect(infractions(fichiers)).toEqual([])
  })

  it('une nouvelle application naît détachée', () => {
    const dossiers = new Set(Object.keys(web).map((f) => /^\.\.\/\.\.\/apps\/([^/]+)/.exec(f)?.[1]).filter((s) => !!s))
    expect([...dossiers].sort()).toEqual([...DETACHES, ...Object.keys(LIES)].sort())
  })

  it('repère chaque entorse', () => {
    const fautes = (f: string, t: string) => infractions({ [f]: t }).length
    expect(fautes('socle/registre.ts', "import { app } from '../apps/estompe/lib/store.svelte'")).toBe(1)
    expect(fautes('socle/lib/ui.ts', "import { tirelire } from '../../apps/tirelire/tirelire.svelte'")).toBe(1)
    expect(fautes('socle/lib/platform.ts', "import type { Shot } from '../../plbls/src/signalements/report'")).toBe(0)
    expect(fautes('apps/pellicule/api.ts', "import type { Voyage } from '../voyages/api'")).toBe(1)
    expect(fautes('apps/pellicule/api.ts', "import { app } from '../estompe/lib/store.svelte'\nimport { requestAt } from '../../socle/http'\nimport './vues'")).toBe(1)
    expect(fautes('plbls/src/views/Shell.svelte', "const p = () => import('../../../apps/pellicule/PelliculeSpace.svelte')")).toBe(1)
    expect(fautes('apps/estompe/lib/api.ts', "export * from '../../pellicule/api'")).toBe(1)
    expect(fautes('apps/estompe/lib/store.svelte.ts', "import { lieux } from '../../../plbls/src/lib/lieux'")).toBe(1)
    expect(fautes('apps/ia/ia.ts', "import { app } from '../estompe/lib/store.svelte'")).toBe(0)
    expect(fautes('plbls/src/services.ts', "import { servicePellicule } from '../../apps/pellicule/service'")).toBe(0)
  })
})
