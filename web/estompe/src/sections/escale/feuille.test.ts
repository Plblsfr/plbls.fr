import { describe, expect, it } from 'vitest'
import { calculEssai, partageEssai, voyageEssai } from './essais'
import { feuilleDeRoute, feuilleTexte, frise, pointsApercu, resumeCarte } from './feuille'

describe('feuille de route (C11)', () => {
  const f = JSON.parse(JSON.stringify(feuilleDeRoute(voyageEssai)).replace(/\u00a0/g, ' ')) as ReturnType<typeof feuilleDeRoute>

  it('reprend le voyage jour par jour, heures de Paris, lignes dans l’ordre', () => {
    expect(f.titre).toBe('Lyon → Biarritz')
    expect(f.periode).toBe('13 – 14 juin')
    expect(f.vehicule).toBe('Clio · gazole · 5,4 L/100')
    expect(f.jours).toHaveLength(2)
    const lignes = f.jours[0].lignes
    expect(lignes[0].genre).toBe('depart')
    expect(lignes[0].heure).toBe('08:00')
    expect(lignes.at(-1)?.genre).toBe('nuit')
    expect(lignes.at(-1)?.detail).toContain('l’heure limite 19:00')
    expect(lignes.map((l) => Date.parse(l.instant))).toEqual([...lignes.map((l) => Date.parse(l.instant))].sort((a, b) => a - b))
    expect(f.jours[1].lignes.at(-1)?.detail).toContain('péage 26,70 € (estimé)')
  })

  it('donne les coûts, l’hôtel à saisir et les crédits', () => {
    expect(f.couts.map((c) => c.label)).toEqual(['Gazole', 'Péage', 'Hôtel', 'Total'])
    expect(f.couts.at(-1)?.valeur).toBe('124,22 €')
    expect(f.couts[2].valeur).toBe('à saisir')
    expect(f.credits).toMatch(/IGN/)
    expect(feuilleTexte(f)).toContain('Coût du jour')
  })

  it('se construit aussi depuis un voyage partagé, sans réseau', () => {
    expect(feuilleDeRoute(partageEssai).jours).toHaveLength(2)
    expect(JSON.parse(JSON.stringify(resumeCarte(partageEssai)).replace(/\u00a0/g, ' '))).toMatchObject({ titre: 'Lyon → Biarritz', distance: '812 km', route: '10 h 40', cout: '124,22 €' })
    expect(resumeCarte({ ...partageEssai, calcul: null })).toBeNull()
  })

  it('ne répète pas l’hébergement quand l’arrivée porte son nom', () => {
    const calcul = partageEssai.calcul!
    const [j0, ...reste] = calcul.jours
    const hebergement = { nom: 'B&B Hôtel Moulins' } as NonNullable<NonNullable<typeof j0.nuit>['hebergement']>
    const jour = { ...j0, arrivee: { ...j0.arrivee, nom: 'B&B Hôtel Moulins' }, nuit: { ...j0.nuit!, hebergement } }
    const r = resumeCarte({ ...partageEssai, calcul: { ...calcul, jours: [jour, ...reste] } })
    expect(r?.lignes.find((l) => l.texte.startsWith('Nuit'))?.texte).toBe('Nuit · B&B Hôtel Moulins')
  })

  it('place départ, nuit et arrivée sur l’aperçu et découpe la frise', () => {
    expect(pointsApercu(voyageEssai).map((p) => p.genre).filter((g) => g !== 'arret')).toEqual(['depart', 'nuit', 'arrivee'])
    const { segments } = frise(calculEssai.jours[1])
    expect(segments.map((s) => s.genre)).toEqual(['route', 'pause', 'route'])
  })
})
