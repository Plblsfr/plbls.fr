import '../../plbls/src/services'
import { describe, expect, it } from 'vitest'
import { lieux } from '../../plbls/src/lib/lieux'
import { ongletsService } from '../../plbls/src/lib/ongletsservice'
import { parseHash } from '../../socle/lib/route.svelte'
import { servicesNav, titrePage } from '../../plbls/src/lib/servicesnav'
import { app } from '../estompe/lib/store.svelte'
import type { Album } from './api'
import { repriseAlbum } from './service'
import { hrefPellicule } from './vues'

const MAINTENANT = Date.parse('2026-12-25T18:00:00')
const jours = (n: number) => new Date(MAINTENANT + n * 86_400_000).toISOString()

describe('Pellicule, service inscrit au socle', () => {
  it('lit et écrit les adresses des photos', () => {
    expect(parseHash('#/pellicule')).toEqual({ name: 'service', service: 'pellicule', section: undefined, id: undefined })
    expect(parseHash(hrefPellicule('album', 'a 1'))).toEqual({ name: 'service', service: 'pellicule', section: 'album', id: 'a 1' })
    expect(hrefPellicule('album', 'a 1')).toBe('#/pellicule/album/a%201')
  })

  it('donne son titre, ses onglets et ses mots de recherche, seulement avec le droit', () => {
    const route = parseHash('#/pellicule/album/a1')
    expect(servicesNav(route).some((s) => s.id === 'pellicule')).toBe(false)
    app.inscrits.pellicule = true
    expect(servicesNav(route).find((s) => s.actif)?.label).toBe('Pellicule')
    expect(titrePage(route)).toBe('Pellicule · Plbls')
    expect(ongletsService(route)?.liens.filter((l) => l.actif).map((l) => l.label)).toEqual(['Albums'])
    expect(lieux().find((l) => l.href === '#/pellicule/personnes')?.mots).toBe('visages gens')
    expect(app.manque('pellicule')).toBe(false)
    app.inscrits.pellicule = false
    expect(app.manque('pellicule')).toBe(true)
  })

  it('garde le dernier album qui a des photos', () => {
    const a = (id: string, n: number, count: number) => ({ id, name: id, count, updated_at: jours(n) }) as Album
    expect(repriseAlbum([], MAINTENANT)).toBeUndefined()
    expect(repriseAlbum([a('vide', 0, 0), a('vieux', -9, 4), a('récent', -1, 1)], MAINTENANT)).toMatchObject({ titre: 'récent', detail: 'Album, 1 photo' })
  })
})
