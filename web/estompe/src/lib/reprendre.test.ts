import { describe, expect, it } from 'vitest'
import type { VoyageResume } from '../sections/escale/api'
import { repriseFilm, repriseVoyage } from './reprendre.svelte'

const MAINTENANT = Date.parse('2026-12-25T18:00:00')
const jours = (n: number) => new Date(MAINTENANT + n * 86_400_000).toISOString()

describe('reprendre', () => {
  it('ne propose rien sans rien à reprendre', () => {
    expect(repriseFilm(undefined)).toBeUndefined()
    expect(repriseVoyage([], MAINTENANT)).toBeUndefined()
  })

  it('garde le prochain départ, celui du jour compris', () => {
    const v = (id: string, n: number | null) => ({ id, titre: id, depart_at: n === null ? null : jours(n) }) as unknown as VoyageResume
    expect(repriseVoyage([v('loin', 9), v('passé', -2), v('sans', null), v('jour', -0.3)], MAINTENANT)?.titre).toBe('jour')
    expect(repriseVoyage([v('passé', -2), v('sans', null)], MAINTENANT)).toBeUndefined()
  })
})
