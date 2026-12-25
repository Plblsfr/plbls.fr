import { describe, expect, it } from 'vitest'
import type { Media } from './api'
import { avant, cadrage, moisA, positionDe, reperes, parMois, plage, aPreparer, albumsNommes, dansZone, enBlocs, jourCourt, zoneDe, joursRestants, lienActif, parAnciennete, parAnnee, parJour, titreJour, vueDe } from './vues'

const m = (id: string, taken_at: string) => ({ id, taken_at }) as Media

describe('vues de Pellicule', () => {
  it('déduit la vue de l’adresse', () => {
    expect(vueDe()).toBe('photos')
    expect(vueDe('inconnue')).toBe('photos')
    expect(vueDe('corbeille')).toBe('corbeille')
    expect(vueDe('album')).toBe('albums')
    expect(vueDe('album', 'a1')).toBe('album')
    expect(lienActif('album')).toBe('albums')
    expect(vueDe('personnes')).toBe('personnes')
    expect(vueDe('personnes', 'p1')).toBe('personne')
    expect(vueDe('recherche', 'plage')).toBe('recherche')
    expect(vueDe('carte')).toBe('carte')
    expect(lienActif('personne')).toBe('personnes')
    expect(lienActif('recherche')).toBe('photos')
  })

  it('groupe par jour local et titre les jours', () => {
    const jours = parJour([m('c', '2026-12-18T20:00:00'), m('b', '2026-12-18T08:00:00'), m('a', '2026-12-01T12:00:00')])
    expect(jours.map((j) => [j.cle, j.medias.length])).toEqual([['2026-12-18', 2], ['2026-12-01', 1]])
    const ici = new Date(2026, 11, 18, 10)
    expect(titreJour('2026-12-18', ici)).toBe('Aujourd’hui')
    expect(titreJour('2026-12-17', ici)).toBe('Hier')
    expect(titreJour('2026-12-01', ici)).toBe('Mardi 1 décembre')
    expect(titreJour('2025-07-14', ici)).toBe('Lundi 14 juillet 2025')
  })

  it('trie du plus récent au plus ancien et compte les jours de corbeille', () => {
    expect([m('a', '2026-01-01'), m('c', '2026-02-01'), m('b', '2026-02-01')].sort(avant).map((x) => x.id)).toEqual(['c', 'b', 'a'])
    expect(joursRestants('2026-12-01T00:00:00Z', 30, Date.parse('2026-12-18T00:00:00Z'))).toBe(13)
    expect(joursRestants('2026-01-01T00:00:00Z', 30, Date.parse('2026-12-18T00:00:00Z'))).toBe(0)
  })

  it('annonce ce qui reste à préparer', () => {
    expect([null, 30, 600, 3600, 7800].map((s) => aPreparer(14, s))).toEqual(['', ', moins d’une minute', ', environ 10 minutes', ', environ 1 h', ', environ 2 h 10'].map((d) => `Encore 14 photos à préparer${d}.`))
    expect(aPreparer(1, 60)).toBe('Encore 1 photo à préparer, environ 1 minute.')
  })

  it('laisse les jours de moins de quatre photos se suivre', () => {
    const jour = (cle: string, n: number) => ({ cle, medias: Array.from({ length: n }, (_, k) => m(`${cle}-${k}`, `${cle}T12:00:00`)) })
    const blocs = enBlocs([jour('2026-12-09', 1), jour('2026-12-08', 3), jour('2026-12-07', 4), jour('2026-12-06', 2)])
    expect(blocs.map((b) => [b.court, b.jours.length])).toEqual([[true, 2], [false, 1], [true, 1]])
    expect(jourCourt('2025-02-14', new Date(2026, 11, 18))).toBe('Ven. 14 févr.')
    expect(jourCourt('2026-12-17', new Date(2026, 11, 18))).toBe('Hier')
  })

  it('retrouve un album par son nom et les photos d’un coin de carte', () => {
    const albums = [{ name: 'Lisbonne' }, { name: 'Crozon, août 2026' }] as Parameters<typeof albumsNommes>[0]
    expect(albumsNommes(albums, 'lisbo').map((a) => a.name)).toEqual(['Lisbonne'])
    expect(albumsNommes(albums, 'aout crozon').map((a) => a.name)).toEqual(['Crozon, août 2026'])
    expect(albumsNommes(albums, ' ')).toEqual([])
    const zone = zoneDe([{ latitude: 38.7, longitude: -9.2 }, { latitude: 38.72, longitude: -9.1 }])
    expect(dansZone({ latitude: 38.71, longitude: -9.15 }, zone)).toBe(true)
    expect(dansZone({ latitude: 38.7, longitude: -9.2 }, zone)).toBe(true)
    expect(dansZone({ latitude: 47.4, longitude: -0.5 }, zone)).toBe(false)
    expect(dansZone({ latitude: null, longitude: null }, zone)).toBe(false)
  })

  it('groupe la frise par année et les souvenirs par ancienneté', () => {
    expect(parAnnee([{ month: '2026-12', count: 3 }, { month: '2026-01', count: 2 }, { month: '2024-07', count: 5 }]).map((a) => [a.annee, a.total, a.mois.length])).toEqual([['2026', 5, 2], ['2024', 5, 1]])
    const ici = new Date(2026, 11, 20)
    expect(parAnciennete([m('a', '2025-12-20T10:00:00'), m('b', '2023-12-20T10:00:00'), m('c', '2025-12-20T12:00:00')], ici).map((g) => [g.titre, g.medias.length])).toEqual([['Il y a un an', 2], ['Il y a 3 ans', 1]])
  })

  it('cadre un visage dans sa vignette', () => {
    expect(cadrage([null, null, null, null])).toBe('')
    expect(cadrage([0.4, 0.4, 0.2, 0.2])).toBe('background-size: 294.12% auto; background-position: 50% 50%')
    expect(cadrage([0, 0, 1, 1])).toBe('background-size: 100% auto; background-position: 50% 50%')
  })

  it('groupe les jours par mois et choisit une plage', () => {
    const mois = parMois(parJour([m('c', '2026-12-18T20:00:00'), m('b', '2026-12-02T08:00:00'), m('a', '2026-11-30T12:00:00')]))
    expect(mois.map((x) => [x.cle, x.titre, x.jours.length])).toEqual([['2026-12', 'Décembre 2026', 2], ['2026-11', 'Novembre 2026', 1]])
    expect(plage(['a', 'b', 'c', 'd'], 'c', 'a')).toEqual(['a', 'b', 'c'])
    expect(plage(['a', 'b'], 'x', 'b')).toEqual(['b'])
  })

  it('place les années de la frise au prorata des photos', () => {
    const mois = [{ month: '2026-12', count: 50 }, { month: '2026-01', count: 25 }, { month: '2024-07', count: 25 }]
    expect(reperes(mois)).toEqual([{ annee: '2026', position: 0 }, { annee: '2024', position: 0.75 }])
    expect(positionDe('2026-01', mois)).toBe(0.5)
    expect(positionDe('2025-03', mois)).toBe(0.75)
    expect([0, 0.49, 0.5, 0.8, 1].map((p) => moisA(p, mois))).toEqual(['2026-12', '2026-12', '2026-01', '2024-07', '2024-07'])
  })
})
