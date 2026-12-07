import { describe, expect, it } from 'vitest'
import composantsMd from '../COMPOSANTS.md?raw'
import index from '../src/index.ts?raw'
import vitrine from '../vitrine/Vitrine.svelte?raw'
import { FICHES } from './fiches'
import { genererDoc } from './generer'

const composants = [...index.matchAll(/default as (\w+) \} from '\.\/composants\//g)].map((m) => m[1])

describe('documentation', () => {
  it('chaque composant exporté a sa fiche et sa démonstration', () => {
    expect(composants.length).toBeGreaterThan(15)
    const noms = new Set(FICHES.map((f) => f.nom))
    for (const c of composants) {
      expect(noms.has(c), `fiche de ${c} dans doc/fiches.ts`).toBe(true)
      expect(vitrine.includes(`{#snippet demo${c}()}`), `démonstration de ${c} dans vitrine/Vitrine.svelte`).toBe(true)
    }
  })

  it('COMPOSANTS.md est à jour', async () => {
    const attendu = genererDoc()
    if (import.meta.env.DOC) {
      const fs = await import(['node', 'fs'].join(':'))
      fs.writeFileSync(`${(import.meta as ImportMeta & { dirname: string }).dirname}/../COMPOSANTS.md`, attendu)
      return
    }
    expect(composantsMd).toBe(attendu)
  })
})
