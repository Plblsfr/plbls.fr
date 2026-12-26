import { describe, expect, it } from 'vitest'
import type { Abonnement } from './api'
import { abregeDe, apresReponse, arcs, cartesDe, CIRCONFERENCE, comparaison, demanderParDefaut, descriptionAnneau, ecartTotal, groupesAbonnements, hauteur, lignes, milieu, moisDe, moyenneAvant, moyenneHistorique, mouvements, parJour, porteeReponse, portees, precision, raisonDe, repere, restantes, segmentsDe, titreDe, voisines } from './calculs'
import { operation, periode, point, question, resume } from './essais'

const n = (t: string) => t.replace(/[  ]/g, ' ')

describe('périodes', () => {
  const liste = [periode(2026, 11, { current: true, complete: false }), periode(2026, 10), periode(2026, 9)]

  it('trouve la précédente et la suivante, la plus récente par défaut', () => {
    expect(voisines(liste, undefined)).toMatchObject({ courante: { id: '2026-11-01' }, precedente: { id: '2026-10-01' }, suivante: null })
    expect(voisines(liste, '2026-09-01')).toMatchObject({ precedente: null, suivante: { id: '2026-10-01' } })
    expect(voisines(liste, '2020-01-01').courante).toBeNull()
  })

  it('nomme une période par le mois qui en contient le milieu', () => {
    const decalee = { id: '2026-02-07', start: '2026-02-07', end: '2026-03-06', label: '7 février – 6 mars 2026', current: false, complete: true }
    expect(milieu(decalee)).toBe('2026-02-20')
    expect(titreDe(decalee)).toBe('7 février – 6 mars 2026')
    expect(titreDe(liste[0])).toBe('Novembre 2026')
    expect(abregeDe(liste[0])).toBe('Nov.')
    expect(moisDe(liste[1])).toBe('octobre')
  })
})

describe('lignes de l’accueil et écarts', () => {
  const oct = resume(periode(2026, 10), [['logement', 78_000], ['courses', 39_800], ['transport', 20_500], ['loisirs', 3_000]])
  const nov = resume(periode(2026, 11), [['logement', 78_000], ['courses', 41_200], ['restaurants', 14_200], ['transport', 18_700]], {
    previous: { period: oct.period!, total: oct.total, difference: 12_800, change_bp: 900 }, to_confirm: { key: 'a_confirmer', name: 'À confirmer', amount: 9_400, share_bp: 600, operations: 3 },
  })

  it('calcule l’écart de chaque catégorie avec le résumé de la période précédente', () => {
    const l = lignes(nov, oct)
    expect(l.map((x) => [x.key, x.montant, x.ecart])).toEqual([['logement', 78_000, 0], ['courses', 41_200, 1_400], ['transport', 18_700, -1_800], ['restaurants', 14_200, 14_200], ['loisirs', 0, -3_000]])
    expect(ecartTotal(nov)).toBe(12_800)
  })

  it('mois en cours : compare au même jour, pas au mois entier', () => {
    const entier = resume(periode(2026, 10), [['courses', 39_800]])
    const enCours = resume(periode(2026, 11, { current: true }), [['courses', 12_000]], {
      previous: { period: entier.period!, total: 39_800, difference: -27_800, change_bp: -7000, same_day: { date: '2026-10-25', total: 12_000, difference: 0, change_bp: 0, categories: [{ key: 'courses', name: 'Courses', amount: 12_000, share_bp: 10_000, operations: 1 }], to_confirm: { key: 'a_confirmer', name: 'À classer', amount: 0, share_bp: 0, operations: 0 } } },
    })
    expect(lignes(enCours, entier)[0].ecart).toBe(0)
    expect(ecartTotal(enCours)).toBe(0)
    expect(n(repere(enCours)!.colonne)).toBe('au 25 oct.')
    expect(comparaison(0, repere(enCours)!.phrase)).toBe('Comme au 25 octobre')
    expect(n(comparaison(21_600, repere(enCours)!.phrase))).toBe('+216 € par rapport au 25 octobre')
    const fini = { ...enCours, previous: { period: entier.period!, total: 39_800, difference: -27_800, change_bp: -7000 } }
    expect(repere(fini)).toEqual({ colonne: 'écart oct.', phrase: 'octobre' })
    expect(n(comparaison(-27_800, 'octobre'))).toBe('−278 € par rapport à octobre')
  })

  it('n’écrit pas deux fois le nom du commerçant', () => {
    const o = { merchant_name: 'Crêperie du Steïr', merchant: 'CREPERIE DU STEIR', label: 'CARTE CREPERIE', category_source: null }
    expect(precision(o)).toBe('')
    expect(precision({ ...o, merchant: 'CREPERIE QUIMPER' })).toBe('CREPERIE QUIMPER')
    expect(precision({ ...o, category_source: 'manuelle' })).toBe('classée par toi')
  })

  it('sans résumé précédent, pas d’écart', () => {
    expect(lignes(nov, null).every((x) => x.ecart === null && x.precedent === null)).toBe(true)
    expect(ecartTotal(oct)).toBeNull()
  })

  it('décrit l’anneau en toutes lettres', () => {
    expect(n(descriptionAnneau(lignes(nov, oct), nov))).toBe('Répartition des dépenses de novembre 2026 : Logement 780 €, Courses 412 €, Transport 187 €, Restaurants 142 €, à classer 94 €')
  })

  it('découpe l’anneau en arcs proportionnels avec un espace, sans segment négatif ou nul', () => {
    const a = arcs(segmentsDe(lignes(nov, oct), nov))
    expect(a.map((x) => x.key)).toEqual(['logement', 'courses', 'transport', 'restaurants', 'a_confirmer'])
    const somme = a.reduce((s, x) => s + x.longueur, 0)
    expect(somme).toBeCloseTo(CIRCONFERENCE, 5)
    expect(a[0].offset).toBe('0.0')
    expect(Number(a[1].offset)).toBeCloseTo(-a[0].longueur, 1)
    const [trait, vide] = a[0].dash.split(' ').map(Number)
    expect(trait).toBeCloseTo(a[0].longueur - 2, 1)
    expect(trait + vide).toBeCloseTo(CIRCONFERENCE, 1)
    expect(arcs([{ key: 'courses', montant: -500 }, { key: 'logement', montant: 0 }])).toEqual([])
    expect(arcs([{ key: 'courses', montant: 100 }])[0].dash.split(' ').map(Number)[0]).toBeCloseTo(CIRCONFERENCE, 1)
  })

  it('un segment minuscule reste visible', () => {
    const [, petit] = arcs([{ key: 'logement', montant: 1_000_000 }, { key: 'courses', montant: 1 }])
    expect(Number(petit.dash.split(' ')[0])).toBeGreaterThan(0)
  })
})

describe('détail et évolution', () => {
  it('groupe les opérations par jour, du plus récent au plus ancien', () => {
    const j = parJour([operation(1, { counted_date: '2026-11-18' }), operation(2, { counted_date: '2026-11-24' }), operation(3, { counted_date: '2026-11-18' })])
    expect(j.map((x) => [x.jour, x.operations.map((o) => o.id)])).toEqual([['2026-11-24', [2]], ['2026-11-18', [3, 1]]])
  })

  const points = Array.from({ length: 12 }, (_, i) => {
    const m = ((i + 11) % 12) + 1
    const a = i === 0 ? 2025 : 2026
    return point(periode(a, m, i === 11 ? { current: true, complete: false } : {}), 170_000 + i * 1_000, { restaurants: i < 6 ? 10_000 : 14_000, transport: i < 6 ? 20_000 : 17_500, courses: 40_000 })
  })

  it('moyenne sur les périodes complètes, hauteur des barres', () => {
    expect(moyenneHistorique(points)).toEqual({ montant: 175_000, mois: 11 })
    expect(moyenneHistorique([])).toBeNull()
    expect(hauteur(90, 180)).toBe(50)
    expect(hauteur(1, 100_000)).toBe(2)
    expect(hauteur(-5, 100)).toBe(0)
  })

  it('moyenne habituelle d’une catégorie sur les 3 périodes complètes qui précèdent', () => {
    expect(moyenneAvant(points, 'restaurants', '2026-11-01')).toEqual({ montant: 14_000, mois: 3 })
    expect(moyenneAvant(points, 'courses', '2025-12-01')).toBeNull()
  })

  it('ce qui a le plus bougé : moitié récente contre moitié ancienne, au-delà de 10 €', () => {
    expect(mouvements(points).map((m) => [m.key, m.ecart])).toEqual([['restaurants', 4_000], ['transport', -2_500]])
    expect(mouvements(points.slice(0, 3))).toEqual([])
  })
})

describe('abonnements', () => {
  const abo = (name: string, a: Partial<Abonnement>): Abonnement => ({ merchant_id: 1, name, category: 'abonnements', category_name: 'Abonnements et télécom', cadence: 'monthly', amount: 1999, occurrences: 4, first: '2026-08-12', last: '2026-11-12', next: '2026-12-12', monthly: 1999, ...a })

  it('groupe par cadence, montant et prochaine échéance', () => {
    const g = groupesAbonnements([abo('Mobile', {}), abo('Loyer', { category: 'logement', category_name: 'Logement', amount: 78_000, monthly: 78_000, next: '2026-12-05' }),
      abo('Assurance auto', { category: 'transport', category_name: 'Transport', cadence: 'yearly', amount: 61_200, monthly: 5_100, next: '2027-03-02' }), abo('Carte', { category: 'impots_banque', category_name: 'Impôts et banque', cadence: 'yearly', amount: 4_500, monthly: 375, next: '2027-01-10' })])
    expect(g.map((x) => x.titre)).toEqual(['Chaque mois', 'Chaque année'])
    expect(g[0].lignes.map((l) => [l.nom, l.info, n(l.montant), l.cadence])).toEqual([['Loyer', 'Logement · prochain le 5 déc.', '780,00 €', 'mensuel'], ['Mobile', 'Abonnements et télécom · le 12 déc.', '19,99 €', 'mensuel']])
    expect(g[1].lignes.map((l) => [l.info, n(l.cadence)])).toEqual([['Transport · en mars', '51 € / mois'], ['Impôts et banque · en janvier', '3,75 € / mois']])
    expect(groupesAbonnements([])).toEqual([])
  })

  it('distingue deux lignes du même commerçant', () => {
    const ids = groupesAbonnements([abo('Hyper du Pont', { amount: 6000, monthly: 6000 }), abo('Hyper du Pont', { amount: 9000, monthly: 9000 }), abo('Hyper du Pont', { cadence: 'yearly' })]).flatMap((g) => g.lignes.map((l) => l.id))
    expect(new Set(ids).size).toBe(3)
  })
})

describe('questions', () => {
  const qs = [question(4, [11, 12], { reason: 'naf_ambigu', suggestion: 'transport' }), question(5, [13]), question(null, [14], { reason: 'sans_commercant' })]

  it('une carte par opération, dans l’ordre des groupes', () => {
    expect(cartesDe(qs).map((c) => c.operation.id)).toEqual([11, 12, 13, 14])
  })

  it('dit pourquoi on demande, sans mot de métier ni catégorie devinée', () => {
    expect(raisonDe(qs[0])).toBe('Ce commerce vend plusieurs choses.')
    expect(raisonDe(qs[1])).toBe('Tirelire ne connaît pas ce commerçant.')
    expect(raisonDe(qs[2])).toBe('La banque ne dit pas à qui tu as payé.')
  })

  it('« toujours me demander » cochée d’avance seulement si la personne l’a demandé', () => {
    expect(qs.map(demanderParDefaut)).toEqual([false, false, false])
    expect(demanderParDefaut(question(6, [1], { reason: 'ambigu' }))).toBe(true)
    expect(porteeReponse(false, 8)).toBe('Ta réponse vaudra pour ses 8 dépenses, et pour les prochaines.')
    expect(porteeReponse(false, 1)).toBe('Ta réponse vaudra aussi pour les prochaines.')
    expect(porteeReponse(true, 8)).toBe('Tirelire te redemandera à chaque fois.')
  })

  it('cochée : cette opération et marquage ambigu si besoin ; décochée : tout le commerçant', () => {
    expect(portees(true, qs[0])).toEqual({ portee: 'operation', marquer: true })
    expect(portees(true, question(6, [1], { reason: 'ambigu' }))).toEqual({ portee: 'operation', marquer: false })
    expect(portees(false, qs[1])).toEqual({ portee: 'merchant', marquer: false })
    expect(portees(false, qs[2])).toEqual({ portee: 'operation', marquer: false })
  })

  it('une réponse pour tout le commerçant règle ses autres cartes', () => {
    const cartes = cartesDe(qs)
    const seule = apresReponse(cartes, new Set(), cartes[0], 'operation')
    expect(restantes(cartes, seule).map((c) => c.operation.id)).toEqual([12, 13, 14])
    const tout = apresReponse(cartes, new Set(), cartes[0], 'merchant')
    expect(restantes(cartes, tout).map((c) => c.operation.id)).toEqual([13, 14])
    const sans = apresReponse(cartes, tout, cartes[3], 'merchant')
    expect(restantes(cartes, sans).map((c) => c.operation.id)).toEqual([13])
  })
})
