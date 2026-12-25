import { describe, expect, it, vi } from 'vitest'
import { sectionDe } from './battement'
import { hrefs, parseHash, router } from './route.svelte'

describe('route de la section Stats', () => {
  it('lit #/stats, sa sous-section et son identifiant', () => {
    expect(parseHash('#/stats')).toEqual({ name: 'stats', section: undefined, id: undefined, detail: undefined })
    expect(parseHash('#/stats/recaps')).toEqual({ name: 'stats', section: 'recaps', id: undefined, detail: undefined })
    expect(parseHash('#/stats/recaps/12')).toEqual({ name: 'stats', section: 'recaps', id: '12', detail: undefined })
    expect(parseHash('#/stats/admin/personnes/kc%2Fa')).toEqual({ name: 'stats', section: 'admin', id: 'personnes', detail: 'kc/a' })
  })

  it('écrit les liens de la section', () => {
    expect(hrefs.stats()).toBe('#/stats')
    expect(hrefs.stats('partage')).toBe('#/stats/partage')
    expect(hrefs.stats('recaps', 12)).toBe('#/stats/recaps/12')
    expect(hrefs.stats('admin', 'personnes', 'kc/a')).toBe('#/stats/admin/personnes/kc%2Fa')
  })

  it('le battement range la route dans la section sablier', () => {
    expect(sectionDe(parseHash('#/stats/recaps').name)).toBe('sablier')
  })
})

describe('route de la section Tirelire', () => {
  it('garde l’onglet d’un salon de vidéos dans l’adresse', () => {
    expect(hrefs.channel('s1', 'v1', 'chat')).toBe('#/s/s1/v1?onglet=chat')
    expect(parseHash('#/s/s1/v1?onglet=chat')).toEqual({ name: 'channel', serverId: 's1', channelId: 'v1', messageId: undefined, requete: 'onglet=chat' })
    expect(parseHash('#/s/s1/v1/42')).toEqual({ name: 'channel', serverId: 's1', channelId: 'v1', messageId: '42' })
  })
  it('lit et écrit les adresses de Tirelire', () => {
    expect(parseHash('#/tirelire')).toEqual({ name: 'tirelire', section: undefined, id: undefined })
    expect(parseHash('#/tirelire/operations/42')).toEqual({ name: 'tirelire', section: 'operations', id: '42' })
    expect(hrefs.tirelire()).toBe('#/tirelire')
    expect(hrefs.tirelire('import')).toBe('#/tirelire/import')
    expect(hrefs.tirelire('operations', 42)).toBe('#/tirelire/operations/42')
    expect(hrefs.tirelire('operations', undefined, 'q=caf%C3%A9&min=500')).toBe('#/tirelire/operations?q=caf%C3%A9&min=500')
    expect(parseHash('#/tirelire/operations?q=a%2Fb%3Fc&from=2026-11-01')).toEqual({ name: 'tirelire', section: 'operations', id: undefined, requete: 'q=a%2Fb%3Fc&from=2026-11-01' })
    expect(parseHash('#/tirelire/operations/42?q=x')).toEqual({ name: 'tirelire', section: 'operations', id: '42', requete: 'q=x' })
    expect(parseHash('#/tirelire/operations?')).toEqual({ name: 'tirelire', section: 'operations', id: undefined })
    expect(sectionDe(parseHash('#/tirelire').name)).toBe('autre')
    expect(parseHash('#/griffon/note/0b8f')).toEqual({ name: 'griffon', section: 'note', id: '0b8f' })
    expect(parseHash('#/griffon/recherche?q=cr%C3%AApe')).toEqual({ name: 'griffon', section: 'recherche', id: undefined, requete: 'q=cr%C3%AApe' })
    expect(hrefs.griffon('lien', 'Plan/étapes')).toBe('#/griffon/lien/Plan%2F%C3%A9tapes')
    expect(hrefs.griffon('recherche', undefined, 'q=a')).toBe('#/griffon/recherche?q=a')
  })
})

describe('route de Pellicule', () => {
  it('lit et écrit les adresses des photos', () => {
    expect(parseHash('#/pellicule')).toEqual({ name: 'pellicule', section: undefined, id: undefined })
    expect(parseHash('#/pellicule/album/a%201')).toEqual({ name: 'pellicule', section: 'album', id: 'a 1' })
    expect(hrefs.pellicule()).toBe('#/pellicule')
    expect(hrefs.pellicule('album', 'a 1')).toBe('#/pellicule/album/a%201')
  })
})

describe('route du bloc Voyages', () => {
  it('lit et écrit les adresses des voyages', () => {
    expect(parseHash('#/voyages')).toEqual({ name: 'voyages', section: undefined, id: undefined, detail: undefined })
    expect(parseHash('#/voyages/v/abc')).toEqual({ name: 'voyages', section: 'v', id: 'abc', detail: undefined })
    expect(parseHash('#/voyages/v/abc/feuille')).toEqual({ name: 'voyages', section: 'v', id: 'abc', detail: 'feuille' })
    expect(parseHash('#/voyages/vehicules')).toEqual({ name: 'voyages', section: 'vehicules', id: undefined, detail: undefined })
    expect(parseHash('#/voyages/partage/abc?m=42')).toEqual({ name: 'voyages', section: 'partage', id: 'abc', detail: undefined, requete: 'm=42' })
    expect(hrefs.voyages()).toBe('#/voyages')
    expect(hrefs.voyages('v', 'abc', 'feuille')).toBe('#/voyages/v/abc/feuille')
    expect(hrefs.voyages('vehicules')).toBe('#/voyages/vehicules')
    expect(hrefs.voyages('partage', 'abc', undefined, 'm=42')).toBe('#/voyages/partage/abc?m=42')
  })
})

describe('une adresse par page de réglages et par fiche', () => {
  it('lit et écrit les réglages, l’administration, Entracte et Régie', () => {
    expect(parseHash(hrefs.parametres())).toEqual({ name: 'parametres', section: undefined })
    expect(parseHash(hrefs.parametres('notifications'))).toEqual({ name: 'parametres', section: 'notifications' })
    expect(parseHash(hrefs.reglagesServeur('s1', 'roles'))).toEqual({ name: 'channel', serverId: 's1', reglages: 'roles' })
    expect(parseHash(hrefs.reglagesServeur('s1'))).toEqual({ name: 'channel', serverId: 's1', reglages: '' })
    expect(parseHash('#/admin/acces/journal')).toEqual({ name: 'admin', section: 'acces', id: 'journal' })
    expect(parseHash(hrefs.films('admin', 'fiche', 'radarr-12'))).toEqual({ name: 'films', section: 'admin', id: 'fiche', detail: 'radarr-12' })
    expect(parseHash(`${hrefs.regie('sheet', 'radarr', 12)}?q=orb`)).toEqual({ name: 'regie', section: 'sheet', id: 'radarr', detail: '12', requete: 'q=orb' })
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
    router.go('#/griffon/note/n1')
    router.go(hrefs.parametres('compte'))
    expect(router.page).toMatchObject({ name: 'griffon', id: 'n1' })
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
