import { describe, expect, it, vi } from 'vitest'
import { sectionDe } from '../../apps/stats/battement'
import '../../plbls/src/services'
import { hrefStats } from '../../apps/stats/adresses'
import { hrefFilms } from '../../apps/entracte/adresses'
import { hrefVoyages } from '../../apps/voyages/adresses'
import { hrefTirelire } from '../../apps/tirelire/vues'
import { hrefs, nomDeRoute, parseHash, router } from './route.svelte'

describe('route de la section Stats', () => {
  it('lit #/stats, sa sous-section et son identifiant', () => {
    expect(parseHash('#/stats')).toEqual({ name: 'service', service: 'stats', section: undefined, id: undefined, detail: undefined })
    expect(parseHash('#/stats/recaps')).toEqual({ name: 'service', service: 'stats', section: 'recaps', id: undefined, detail: undefined })
    expect(parseHash('#/stats/recaps/12')).toEqual({ name: 'service', service: 'stats', section: 'recaps', id: '12', detail: undefined })
    expect(parseHash('#/stats/admin/personnes/kc%2Fa')).toEqual({ name: 'service', service: 'stats', section: 'admin', id: 'personnes', detail: 'kc/a' })
  })

  it('écrit les liens de la section', () => {
    expect(hrefStats()).toBe('#/stats')
    expect(hrefStats('partage')).toBe('#/stats/partage')
    expect(hrefStats('recaps', 12)).toBe('#/stats/recaps/12')
    expect(hrefStats('admin', 'personnes', 'kc/a')).toBe('#/stats/admin/personnes/kc%2Fa')
  })

  it('le battement range la route dans la section sablier', () => {
    expect(sectionDe(nomDeRoute(parseHash('#/stats/recaps')))).toBe('sablier')
  })
})

describe('route de la section Tirelire', () => {
  it('garde l’onglet d’un salon de vidéos dans l’adresse', () => {
    expect(hrefs.channel('s1', 'v1', 'chat')).toBe('#/s/s1/v1?onglet=chat')
    expect(parseHash('#/s/s1/v1?onglet=chat')).toEqual({ name: 'channel', serverId: 's1', channelId: 'v1', messageId: undefined, requete: 'onglet=chat' })
    expect(parseHash('#/s/s1/v1/42')).toEqual({ name: 'channel', serverId: 's1', channelId: 'v1', messageId: '42' })
  })
  it('lit et écrit les adresses de Tirelire', () => {
    expect(parseHash('#/tirelire')).toEqual({ name: 'service', service: 'tirelire', section: undefined, id: undefined })
    expect(parseHash('#/tirelire/operations/42')).toEqual({ name: 'service', service: 'tirelire', section: 'operations', id: '42' })
    expect(hrefTirelire()).toBe('#/tirelire')
    expect(hrefTirelire('import')).toBe('#/tirelire/import')
    expect(hrefTirelire('operations', 42)).toBe('#/tirelire/operations/42')
    expect(hrefTirelire('operations', undefined, 'q=caf%C3%A9&min=500')).toBe('#/tirelire/operations?q=caf%C3%A9&min=500')
    expect(parseHash('#/tirelire/operations?q=a%2Fb%3Fc&from=2026-11-01')).toEqual({ name: 'service', service: 'tirelire', section: 'operations', id: undefined, requete: 'q=a%2Fb%3Fc&from=2026-11-01' })
    expect(parseHash('#/tirelire/operations/42?q=x')).toEqual({ name: 'service', service: 'tirelire', section: 'operations', id: '42', requete: 'q=x' })
    expect(parseHash('#/tirelire/operations?')).toEqual({ name: 'service', service: 'tirelire', section: 'operations', id: undefined })
    expect(sectionDe(nomDeRoute(parseHash('#/tirelire')))).toBe('autre')
    expect(parseHash('#/griffon/note/0b8f')).toEqual({ name: 'home' })
  })
})

describe('route du bloc Voyages', () => {
  it('lit et écrit les adresses des voyages', () => {
    expect(parseHash('#/voyages')).toEqual({ name: 'service', service: 'voyages', section: undefined, id: undefined, detail: undefined })
    expect(parseHash('#/voyages/v/abc')).toEqual({ name: 'service', service: 'voyages', section: 'v', id: 'abc', detail: undefined })
    expect(parseHash('#/voyages/v/abc/feuille')).toEqual({ name: 'service', service: 'voyages', section: 'v', id: 'abc', detail: 'feuille' })
    expect(parseHash('#/voyages/vehicules')).toEqual({ name: 'service', service: 'voyages', section: 'vehicules', id: undefined, detail: undefined })
    expect(parseHash('#/voyages/partage/abc?m=42')).toEqual({ name: 'service', service: 'voyages', section: 'partage', id: 'abc', detail: undefined, requete: 'm=42' })
    expect(hrefVoyages()).toBe('#/voyages')
    expect(hrefVoyages('v', 'abc', 'feuille')).toBe('#/voyages/v/abc/feuille')
    expect(hrefVoyages('vehicules')).toBe('#/voyages/vehicules')
    expect(hrefVoyages('partage', 'abc', undefined, 'm=42')).toBe('#/voyages/partage/abc?m=42')
  })
})

describe('une adresse par page de réglages et par fiche', () => {
  it('lit et écrit les réglages, l’administration et Entracte', () => {
    expect(parseHash(hrefs.parametres())).toEqual({ name: 'parametres', section: undefined })
    expect(parseHash(hrefs.parametres('notifications'))).toEqual({ name: 'parametres', section: 'notifications' })
    expect(parseHash(hrefs.reglagesServeur('s1', 'roles'))).toEqual({ name: 'channel', serverId: 's1', reglages: 'roles' })
    expect(parseHash(hrefs.reglagesServeur('s1'))).toEqual({ name: 'channel', serverId: 's1', reglages: '' })
    expect(parseHash(hrefs.admin('logs'))).toEqual({ name: 'admin', section: 'logs', id: undefined })
    expect(parseHash(hrefFilms('admin', 'fiche', 'radarr-12'))).toEqual({ name: 'service', service: 'films', section: 'admin', id: 'fiche', detail: 'radarr-12' })
  })

  it('garde le filtre dans l’adresse sans ajouter d’étape', () => {
    router.go('#/films/movies')
    const avant = history.length
    router.regler({ genre: 'Science fiction', tri: 'titre' })
    router.regler({ tri: '' })
    expect(location.hash).toBe('#/films/movies?genre=Science+fiction')
    expect(router.parametre('genre')).toBe('Science fiction')
    expect(history.length).toBe(avant)
  })

  it('laisse la page d’avant derrière les paramètres', () => {
    router.go('#/tirelire/operations/n1')
    router.go(hrefs.parametres('compte'))
    expect(router.page).toMatchObject({ name: 'service', service: 'tirelire', id: 'n1' })
  })

  it('ouvre puis referme une fiche', async () => {
    router.go('#/admin/acces')
    router.ouvrirFiche('compte', 'a')
    router.ouvrirFiche('compte', 'b')
    expect(router.parametre('compte')).toBe('b')
    router.fermerFiche('compte')
    await vi.waitFor(() => expect(location.hash).toBe('#/admin/acces'))
    expect(router.parametre('compte')).toBe('')
  })
})
