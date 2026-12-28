import { render } from '@testing-library/svelte'
import { describe, expect, it, vi } from 'vitest'
import composantsMd from '../COMPOSANTS.md?raw'
import index from '../src/index.ts?raw'
import kit from '../src/styles/kit.css?raw'
import Vitrine from '../vitrine/Vitrine.svelte'
import { CLASSES } from './classes'
import { FAMILLES, FICHES } from './fiches'
import { genererDoc } from './generer'

const sources = import.meta.glob<string>('../src/composants/*.svelte', { query: '?raw', import: 'default', eager: true })
const partiels = import.meta.glob<string>('../../ui/src/scss/components/_*.scss', { query: '?raw', import: 'default', eager: true })
const composants = Object.entries(sources).map(([chemin, source]) => ({ nom: chemin.replace(/^.*\/|\.svelte$/g, ''), source }))
const sansCommentaires = (css: string) => css.replace(/\/\*[\s\S]*?\*\//g, '').replace(/^\s*\/\/.*$/gm, '')
const racines = (css: string) => new Set([...sansCommentaires(css).matchAll(/\.((?:plbls|v)-[a-z0-9]+(?:-[a-z0-9]+)*)/g)].map((m) => m[1]))

function propsDeclarees(source: string): string[] {
  const bloc = source.match(/let \{([^{}]*(?:\{[^{}]*\}[^{}]*)*)\}\s*:[\s\S]*?= \$props\(\)/)?.[1] ?? ''
  return bloc.replace(/\([^)]*\)|\[[^\]]*\]|'[^']*'/g, '').split(',').map((p) => p.trim().split(/[\s:=]/)[0]).filter((p) => p && !p.startsWith('...'))
}

describe('documentation', () => {
  it('chaque composant du dossier est exporté et a sa fiche', () => {
    expect(composants.length).toBeGreaterThan(15)
    const noms = new Set(FICHES.map((f) => f.nom))
    for (const { nom } of composants) {
      expect(index.includes(`from './composants/${nom}.svelte'`), `export de ${nom} dans src/index.ts`).toBe(true)
      expect(noms.has(nom), `fiche de ${nom} dans doc/fiches.ts`).toBe(true)
    }
  })

  it('chaque fiche décrit les props du composant, sans en oublier ni en garder d’anciennes', () => {
    const oubliees: string[] = []
    const anciennes: string[] = []
    for (const { nom, source } of composants) {
      const fiche = FICHES.find((f) => f.nom === nom)!
      const props = propsDeclarees(source)
      const ecrites = fiche.props.filter((p) => p.nom !== '…').flatMap((p) => p.nom.split(/\s*[,/·]\s*/))
      const reste = fiche.props.filter((p) => p.nom === '…').map((p) => p.role).join(' ')
      oubliees.push(...props.filter((p) => p !== 'class' && !ecrites.includes(p) && !reste.includes(`\`${p}\``)).map((p) => `${nom}.${p}`))
      anciennes.push(...ecrites.filter((p) => !props.includes(p)).map((p) => `${nom}.${p}`))
    }
    expect(oubliees, 'props absentes de doc/fiches.ts').toEqual([])
    expect(anciennes, 'props décrites dans doc/fiches.ts mais absentes du composant').toEqual([])
  })

  it('chaque classe de @plbls/ui et du kit a sa fiche', () => {
    const montrees = racines(CLASSES.map((c) => c.exemple.replace(/class="([^"]*)"/g, (_, v: string) => v.split(' ').map((n) => `.${n}`).join(' '))).join('\n'))
    const attendues = new Set([...Object.values(partiels), kit].flatMap((css) => [...racines(css)]))
    expect(Object.keys(partiels).length).toBeGreaterThan(30)
    expect([...attendues].filter((c) => !montrees.has(c)), 'classes absentes de doc/classes.ts').toEqual([])
    expect([...montrees].filter((c) => !attendues.has(c)), 'classes montrées dans doc/classes.ts mais absentes du CSS').toEqual([])
  })

  it('la page Composants montre chaque fiche, avec sa démonstration', () => {
    vi.stubGlobal('scrollTo', () => {})
    const { container } = render(Vitrine)
    for (const f of FICHES) {
      expect(FAMILLES).toContain(f.famille)
      const section = container.querySelector(`[id="vitrine-${f.nom}"]`)
      expect(section, `${f.nom} absent de la page`).not.toBeNull()
      if (f.html || sources[`../src/composants/${f.nom}.svelte`]) expect(section!.querySelector('.demo')?.childElementCount, `démonstration de ${f.nom} dans vitrine/Vitrine.svelte`).toBeGreaterThan(0)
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
