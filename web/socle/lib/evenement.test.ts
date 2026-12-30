import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('../../apps/estompe/lib/api', () => ({ api: { evenements: vi.fn() } }))

import { api } from '../../apps/estompe/lib/api'
import { DECORS, THEMES, propositionDe, erreurSaisie, etatDe, evenementDu, jourLocal, surtitreDu, type Evenement, type EvenementAdmin } from './evenement'
import { appliquerDecor, evenements } from '../../apps/estompe/lib/evenement.svelte'
import { prefs } from './prefs.svelte'

const jour = (m: number, j: number, a = 2026) => new Date(a, m - 1, j, 12)
const noel: Evenement = { id: 'n', decor: 'noel', name: 'Noël', starts_on: '2026-12-01', ends_on: '2027-01-06', subtitle: '', message: '' }

describe('évènement du jour', () => {
  it('prend la date locale, début et fin inclus', () => {
    expect(jourLocal(new Date(2026, 0, 6, 23, 59))).toBe('2026-01-06')
    expect(evenementDu([noel], '2026-11-30')).toBeNull()
    expect(evenementDu([noel], '2026-12-01')).toBe(noel)
    expect(evenementDu([noel], '2027-01-06')).toBe(noel)
    expect(evenementDu([noel], '2027-01-07')).toBeNull()
  })

  it('ignore un décor inconnu de cette version', () => {
    expect(evenementDu([{ ...noel, decor: 'carnaval' as 'noel' }], '2026-12-10')).toBeNull()
    expect(evenementDu([{ ...noel, decor: 'paques' }], '2026-12-10')?.decor).toBe('paques')
  })
})

describe('surtitre', () => {
  it('compte les jours jusqu’à Noël puis change de surtitre', () => {
    expect(surtitreDu(jour(12, 7), noel)).toBe('J-18 · nuit de Noël')
    expect(surtitreDu(jour(11, 30), noel)).toBe('J-25 · nuit de Noël')
    expect(surtitreDu(jour(12, 24), noel)).toBe('Veillée de Noël')
    expect(surtitreDu(jour(12, 25), noel)).toBe('Joyeux Noël')
    expect(surtitreDu(jour(12, 28), noel)).toBe("Nuit d'hiver")
    expect(surtitreDu(jour(1, 2, 2027), noel)).toBe('Bonne année · 2027')
  })

  it('reprend le surtitre réglé dans l’administration, rien hors évènement', () => {
    expect(surtitreDu(jour(12, 7), { ...noel, subtitle: ' Bonnes fêtes ' })).toBe('Bonnes fêtes')
    expect(surtitreDu(jour(12, 7), null)).toBe('')
  })

  it('prend le surtitre de la recette des autres thèmes', () => {
    expect(surtitreDu(jour(2, 14), { ...noel, decor: 'valentin' })).toBe('14 février · Saint-Valentin')
    expect(surtitreDu(jour(10, 31), { ...noel, decor: 'halloween' })).toBe('31 octobre · Halloween')
  })
})

describe('saisie et état dans l’administration', () => {
  const saisie = { decor: 'noel' as const, name: 'Noël', starts_on: '2026-12-01', ends_on: '2027-01-06', active: true, subtitle: '', message: '' }
  it('vérifie le nom et les dates comme l’API', () => {
    expect(erreurSaisie(saisie)).toBe('')
    expect(erreurSaisie({ ...saisie, name: ' ' })).toBe('Nom requis')
    expect(erreurSaisie({ ...saisie, ends_on: '' })).toBe('Dates de début et de fin requises')
    expect(erreurSaisie({ ...saisie, ends_on: '2026-11-30' })).toBe('La fin doit suivre le début')
    expect(erreurSaisie({ ...saisie, ends_on: '2027-03-03' })).toBe('92 jours au plus')
    expect(erreurSaisie({ ...saisie, ends_on: '2027-03-02' })).toBe('')
  })

  it('distingue en cours, à venir, terminé et inactif', () => {
    const e: EvenementAdmin = { ...noel, active: true, updated_at: '' }
    expect(etatDe(e, '2026-12-07')).toBe('en-cours')
    expect(etatDe(e, '2026-11-07')).toBe('a-venir')
    expect(etatDe(e, '2027-01-07')).toBe('termine')
    expect(etatDe({ ...e, active: false }, '2026-12-07')).toBe('inactif')
  })
})

describe('décor de l’interface', () => {
  beforeEach(() => {
    localStorage.clear()
    prefs.decorsEteints = []
    evenements.remplacer([])
    evenements.actualiserJour(jour(12, 7))
  })

  it('pose data-evenement sur <html> seulement pendant un évènement', () => {
    appliquerDecor(evenements.decor)
    expect(document.documentElement.dataset.evenement).toBeUndefined()
    evenements.remplacer([noel])
    expect(evenements.decor).toBe('noel')
    appliquerDecor(evenements.decor)
    expect(document.documentElement.dataset.evenement).toBe('noel')
    evenements.actualiserJour(jour(1, 7, 2027))
    expect(evenements.decor).toBeNull()
    appliquerDecor(evenements.decor)
    expect(document.documentElement.dataset.evenement).toBeUndefined()
  })

  it('retient le décor éteint par la personne, pour cet évènement seulement', () => {
    evenements.remplacer([noel])
    evenements.basculer()
    expect(evenements.eteint).toBe(true)
    expect(evenements.decor).toBeNull()
    expect(JSON.parse(localStorage.getItem('estompe.prefs')!).decorsEteints).toEqual(['n'])
    evenements.remplacer([{ ...noel, id: 'autre' }])
    expect(evenements.decor).toBe('noel')
    evenements.remplacer([noel])
    evenements.basculer()
    expect(evenements.decor).toBe('noel')
    expect(prefs.decorsEteints).toEqual([])
  })

  it('charge la liste publique et garde une liste vide si l’API échoue', async () => {
    vi.mocked(api.evenements).mockResolvedValueOnce({ events: [noel] })
    await evenements.charger()
    expect(evenements.liste).toEqual([noel])
    vi.mocked(api.evenements).mockRejectedValueOnce(new Error('hors ligne'))
    await evenements.charger()
    expect(evenements.liste).toEqual([noel])
  })
})

describe('recettes de thème', () => {
  it('donne une recette complète à chaque décor proposé', () => {
    expect(DECORS.map((d) => d.label)).toEqual(['Noël', 'Saint-Valentin', 'Pâques', 'Halloween'])
    for (const { valeur } of DECORS) {
      const t = THEMES[valeur]
      expect(t.particules.couleurs.length).toBeGreaterThan(0)
      expect(t.particules.taille[0]).toBeLessThanOrEqual(t.particules.taille[1])
    }
  })
})

describe('dates proposées pour un nouvel évènement', () => {
  it('propose la prochaine occurrence de chaque fête', () => {
    expect(propositionDe('noel', '2026-12-07')).toEqual({ name: 'Noël 2026', starts_on: '2026-12-01', ends_on: '2027-01-06' })
    expect(propositionDe('noel', '2026-12-26')).toEqual({ name: 'Noël 2027', starts_on: '2027-12-01', ends_on: '2028-01-06' })
    expect(propositionDe('valentin', '2026-12-07')).toEqual({ name: 'Saint-Valentin 2027', starts_on: '2027-02-07', ends_on: '2027-02-15' })
    expect(propositionDe('halloween', '2026-12-07')).toEqual({ name: 'Halloween 2027', starts_on: '2027-10-24', ends_on: '2027-11-01' })
    expect(propositionDe('paques', '2026-12-07')).toEqual({ name: 'Pâques 2027', starts_on: '2027-03-21', ends_on: '2027-03-29' })
    expect(propositionDe('paques', '2026-01-10')).toEqual({ name: 'Pâques 2026', starts_on: '2026-03-29', ends_on: '2026-04-06' })
  })
})
