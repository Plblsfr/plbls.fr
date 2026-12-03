import { describe, expect, it, vi } from 'vitest'
import type { DicteeDriver, RappelsDictee } from '../../lib/platform'
import { Dictee } from './dictee.svelte'

function pilote(disponible = true) {
  let r: RappelsDictee | null = null
  const stop = vi.fn(async () => { r?.fin() })
  const p: DicteeDriver = { disponible: vi.fn(async () => disponible), demarrer: vi.fn(async (_l, x) => { r = x; return stop }) }
  return { p, stop, rappels: () => r! }
}

describe('dictée', () => {
  it('indisponible sans pilote ou si la plateforme refuse', async () => {
    expect(await new Dictee(() => undefined).verifier()).toBe(false)
    expect(await new Dictee(() => pilote(false).p).verifier()).toBe(false)
    expect(await new Dictee(() => pilote().p).verifier()).toBe(true)
  })

  it('montre le partiel puis transmet le texte final', async () => {
    const { p, stop, rappels } = pilote()
    const d = new Dictee(() => p)
    const finals: string[] = []
    await d.demarrer((t) => finals.push(t))
    expect(p.demarrer).toHaveBeenCalledWith('fr-FR', expect.anything())
    rappels().partiel('acheter du')
    expect(d.partiel).toBe('acheter du')
    rappels().final(' acheter du pain ')
    rappels().final('  ')
    expect(finals).toEqual(['acheter du pain'])
    expect(d.partiel).toBe('')
    await d.arreter()
    expect(stop).toHaveBeenCalled()
    expect(d.actif).toBe(false)
  })

  it('remonte une erreur de la plateforme', async () => {
    const { p, rappels } = pilote()
    const d = new Dictee(() => p)
    await d.demarrer(() => {})
    rappels().fin('micro refusé')
    expect(d.actif).toBe(false)
    expect(d.erreur).toBe('micro refusé')
  })
})
