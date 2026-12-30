import { describe, expect, it, vi } from 'vitest'
import { ApiError } from '../../apps/estompe/lib/api'
import { Lecture } from './lecture.svelte'

const coupe = () => new ApiError(0, 'network', 'Failed to fetch')

describe('Lecture', () => {
  it('ne rend jamais une liste vide pour une lecture ratée', async () => {
    const l = new Lecture<string[]>(() => Promise.reject(coupe()), 'Impossible de lire les notes.')
    await l.lire()
    expect(l.data).toBeNull()
    expect(l.erreur).toBe('Impossible de lire les notes.')
  })
  it('garde ce qui était lu et l’erreur jusqu’au prochain succès', async () => {
    const source = vi.fn<() => Promise<string[]>>().mockResolvedValueOnce(['a']).mockRejectedValueOnce(coupe()).mockResolvedValueOnce([])
    const l = new Lecture(source)
    await l.lire()
    await l.lire()
    expect(l.data).toEqual(['a'])
    expect(l.erreur).not.toBe('')
    const essai = l.lire()
    expect(l.erreur).not.toBe('')
    await essai
    expect(l.data).toEqual([])
    expect(l.erreur).toBe('')
  })
  it('ignore la réponse d’une lecture dépassée', async () => {
    let finir = (_: string) => {}
    const source = vi.fn<() => Promise<string>>().mockReturnValueOnce(new Promise((r) => (finir = r))).mockResolvedValueOnce('neuf')
    const l = new Lecture(source)
    const vieille = l.lire()
    await l.recommencer()
    finir('vieux')
    await vieille
    expect(l.data).toBe('neuf')
  })
})
