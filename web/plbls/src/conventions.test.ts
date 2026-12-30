import { describe, expect, it } from 'vitest'
import { type IconName, traceIcone } from '@plbls/ui-svelte'

const sources = import.meta.glob<string>(['./**/*.svelte', '../../socle/**/*.svelte', '../../apps/**/*.svelte', '../../../apps/estompe/*/src/**/*.svelte'], { query: '?raw', import: 'default', eager: true })

describe('icônes de l\'app', () => {
  it('trace chaque nom écrit en dur dans le code', () => {
    const noms = new Set<string>()
    for (const src of Object.values(sources)) {
      for (const m of src.matchAll(/<(?:Icon [^>]*?name|(?:BoutonIcone|Bouton|EtatVide|Alerte|Puce|Etiquette) [^>]*?icone)=(?:"([^"]+)"|\{([^}]+)\})/g)) {
        if (m[1]) noms.add(m[1])
        for (const q of (m[2] ?? '').matchAll(/[?:]\s*'([a-z0-9-]+)'/g)) noms.add(q[1])
      }
    }
    expect(noms.size).toBeGreaterThan(30)
    for (const n of noms) expect(traceIcone(n as IconName), n).toMatch(/^<(path|circle|rect|g)/)
  })
})

const fichiers = import.meta.glob(['./**/*.ts', './**/*.svelte', '../../socle/**/*.ts', '../../socle/**/*.svelte', '../../apps/**/*.ts', '../../apps/**/*.svelte', '!../../socle/vendor/**', '!./**/*.test.ts', '!../../{socle,apps}/**/*.test.ts', '../../../packages/ui-svelte/src/**/*.ts', '../../../packages/ui-svelte/src/**/*.svelte', '!../../../packages/ui-svelte/src/**/*.test.ts'], { query: '?raw', import: 'default', eager: true }) as Record<string, string>

describe('boîtes natives interdites', () => {
  it('aucun confirm/alert/prompt dans src/', () => {
    const re = /(^|[^.\w$])(window\.)?(confirm|alert|prompt)\s*\(/
    const trouves = Object.entries(fichiers).filter(([, t]) => t.split('\n').some((l) => re.test(l))).map(([f]) => f)
    expect(Object.keys(fichiers).length).toBeGreaterThan(100)
    expect(trouves).toEqual([])
  })
})

describe('effets dans le gabarit', () => {
  it('aucun {@const} jetable : sans lecture, Svelte ne l\'évalue pas en production', () => {
    const trouves = Object.entries(sources).filter(([, t]) => /\{@const _\w* =/.test(t)).map(([f]) => f)
    expect(trouves).toEqual([])
  })
})
