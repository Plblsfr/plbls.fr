import { fireEvent, render, within } from '@testing-library/svelte'
import { describe, expect, it } from 'vitest'
import Entete from '../../components/Entete.svelte'
import type { Periode } from './api'
import { CATEGORIES, periode, resume } from './essais'
import TirelireAccueil from './TirelireAccueil.svelte'

const n = (t: string | null | undefined) => (t ?? '').replace(/[  ]/g, ' ').replace(/\s+/g, ' ').trim()
const sep = periode(2026, 9)
const oct = resume(periode(2026, 10), [['logement', 78_000], ['courses', 39_800], ['transport', 20_500]])
const nov = resume(periode(2026, 11, { current: true, complete: false }), [['logement', 78_000], ['courses', 41_200], ['transport', 18_700]], {
  known_through: '2026-11-26', questions: 3, previous: { period: oct.period!, total: oct.total, difference: 1_200 - 1_800 + 1_400 + 9_400, change_bp: 100 },
  average: { periods: ['2026-10-01'], total: 179_400, difference: 0, change_bp: 0 }, to_confirm: { key: 'a_confirmer', name: 'À confirmer', amount: 9_400, share_bp: 600, operations: 3 }, income: 264_000,
})
const monter = (p: Partial<{ periodes: Periode[] }> = {}) => {
  render(Entete)
  return render(TirelireAccueil, { resume: { ...nov, period: nov.period! }, precedent: oct, periodes: p.periodes ?? [nov.period!, oct.period!, sep], categories: CATEGORIES, reglage: { period: 'calendaire', start_day: null } })
}

describe('accueil', () => {
  it('période, navigation, total au centre et écart avec la précédente', () => {
    const vue = monter()
    expect(vue.getByRole('heading', { level: 1, name: 'Novembre 2026' })).toBeInTheDocument()
    expect(vue.getByText('en cours · relevés jusqu’au 26 nov.')).toBeInTheDocument()
    expect(vue.getByRole('link', { name: 'Période précédente : Octobre 2026' })).toHaveAttribute('href', '#/tirelire/mois/2026-10-01')
    expect(vue.getByLabelText('Pas de période suivante')).toHaveAttribute('aria-disabled', 'true')
    const anneau = vue.getByRole('img')
    expect(n(anneau.getAttribute('aria-label'))).toBe('Répartition des dépenses de novembre 2026 : Logement 780 €, Courses 412 €, Transport 187 €, à classer 94 €')
    expect(n(vue.container.querySelector('.tir-centre')?.textContent)).toBe('dépensé 1 473 €')
    expect(vue.container.querySelector('.tir-compare')).toHaveClass('tir-hausse')
    expect(n(vue.container.querySelector('.tir-compare')?.textContent)).toBe('+102 € par rapport à octobre')
    expect(n(vue.getByText(/^le mois précédent/).textContent)).toBe('le mois précédent : 1 794 €')
    expect(vue.container.querySelectorAll('circle[data-cle]')).toHaveLength(4)
  })

  it('tableau : montant et écart ; une ligne mène à ses dépenses et met son segment en avant au clavier ou à la souris', async () => {
    const vue = monter()
    const tableau = within(vue.getByRole('region', { name: 'Dépenses par catégorie' }))
    expect(n(tableau.getByText('Catégorie').parentElement?.textContent)).toBe('CatégorieNov.écart oct.')
    const courses = tableau.getByRole('link', { name: /^Courses/ })
    expect(courses).toHaveAttribute('href', '#/tirelire/categorie/courses?periode=2026-11-01')
    expect(n(courses.getAttribute('aria-label'))).toBe('Courses : 412 €, +14 € par rapport à octobre')
    expect(within(courses).getByText(/\+14/)).toHaveClass('tir-hausse')
    expect(within(tableau.getByRole('link', { name: /^Transport/ })).getByText(/^−18/)).toHaveClass('tir-baisse')
    expect(within(tableau.getByRole('link', { name: /^Logement/ })).getByText('=')).toHaveClass('tir-egal')

    await fireEvent.pointerEnter(courses, { pointerType: 'mouse' })
    expect(n(vue.container.querySelector('.tir-centre')?.textContent)).toBe('Courses 412 €')
    expect(n(vue.container.querySelector('.tir-compare')?.textContent)).toBe('+14 € par rapport à octobre')
    expect(vue.container.querySelector('circle[data-cle="courses"]')).toHaveAttribute('stroke-width', '30')
    expect(vue.container.querySelector('circle[data-cle="logement"]')).toHaveAttribute('stroke-opacity', '0.28')
    await fireEvent.pointerLeave(courses)
    expect(n(vue.container.querySelector('.tir-centre')?.textContent)).toBe('dépensé 1 473 €')
  })

  it('carte « à classer » vers les dépenses, revenus et réglage des périodes', () => {
    const vue = monter()
    const carte = vue.getByRole('link', { name: /à classer/ })
    expect(carte).toHaveAttribute('href', '#/tirelire/questions')
    expect(n(carte.textContent)).toBe('94 € à classer 3 dépenses, la partie hachurée Classer')
    expect(n(vue.getByText(/^Revenus/).textContent)).toBe('Revenus 2 640 €')
    expect(vue.getByRole('link', { name: 'Changer' })).toHaveAttribute('href', '#/tirelire/reglages')
  })

  it('période la plus ancienne : la suivante mène à la plus récente par l’adresse courte', () => {
    render(Entete)
    const vue = render(TirelireAccueil, { resume: { ...oct, period: oct.period! }, periodes: [nov.period!, oct.period!] })
    expect(vue.getByRole('link', { name: 'Période suivante : Novembre 2026' })).toHaveAttribute('href', '#/tirelire')
    expect(vue.queryByText('par rapport', { exact: false })).toBeNull()
  })
})
