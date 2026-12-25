import { describe, expect, it } from 'vitest'
import type { VoyageResume } from '../sections/escale/api'
import type { Note } from '../sections/griffon/api'
import type { Album } from '../sections/pellicule/api'
import { quandModifie, repriseAlbum, repriseFilm, repriseNote, repriseVoyage } from './reprendre.svelte'

const MAINTENANT = Date.parse('2026-12-25T18:00:00')
const jours = (n: number) => new Date(MAINTENANT + n * 86_400_000).toISOString()

describe('reprendre', () => {
  it('ne propose rien sans rien à reprendre', () => {
    expect(repriseFilm(undefined)).toBeUndefined()
    expect(repriseNote(undefined, MAINTENANT)).toBeUndefined()
    expect(repriseVoyage([], MAINTENANT)).toBeUndefined()
    expect(repriseAlbum([], MAINTENANT)).toBeUndefined()
  })

  it('dit quand une note a été modifiée, et oublie celles de plus d’un mois', () => {
    expect([0, -1, -2].map((n) => quandModifie(jours(n), MAINTENANT))).toEqual(['aujourd’hui', 'hier', 'le 23 décembre'])
    const note = (n: number) => ({ id: 'n1', title: ' ', updated_at: jours(n) }) as Note
    expect(repriseNote(note(-1), MAINTENANT)).toMatchObject({ titre: 'Sans titre', detail: 'Note modifiée hier' })
    expect(repriseNote(note(-40), MAINTENANT)).toBeUndefined()
  })

  it('garde le prochain départ, celui du jour compris', () => {
    const v = (id: string, n: number | null) => ({ id, titre: id, depart_at: n === null ? null : jours(n) }) as unknown as VoyageResume
    expect(repriseVoyage([v('loin', 9), v('passé', -2), v('sans', null), v('jour', -0.3)], MAINTENANT)?.titre).toBe('jour')
    expect(repriseVoyage([v('passé', -2), v('sans', null)], MAINTENANT)).toBeUndefined()
  })

  it('garde le dernier album qui a des photos', () => {
    const a = (id: string, n: number, count: number) => ({ id, name: id, count, updated_at: jours(n) }) as Album
    expect(repriseAlbum([a('vide', 0, 0), a('vieux', -9, 4), a('récent', -1, 1)], MAINTENANT)).toMatchObject({ titre: 'récent', detail: 'Album, 1 photo' })
  })
})
