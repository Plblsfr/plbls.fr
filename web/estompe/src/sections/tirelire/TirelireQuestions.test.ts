import { fireEvent, render, waitFor, within } from '@testing-library/svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { tirelireApi } from './api'
import { CATEGORIES, operation, periode, question, releve, resume } from './essais'
import TirelireSpace from './TirelireSpace.svelte'
import { tirelire } from './tirelire.svelte'

const n = (t: string | null | undefined) => (t ?? '').replace(/[  ]/g, ' ').replace(/\s+/g, ' ').trim()
const nov = resume(periode(2026, 11), [['restaurants', 14_200], ['courses', 41_200]])
const monter = (section?: string, id?: string, requete?: string) => render(TirelireSpace, { section, id, requete, onmenu: () => {} })

beforeEach(() => {
  tirelire.reinitialiser()
  vi.spyOn(tirelireApi, 'releves').mockResolvedValue([releve(1)])
  vi.spyOn(tirelireApi, 'categories').mockResolvedValue(CATEGORIES)
  vi.spyOn(tirelireApi, 'resume').mockResolvedValue(nov)
  vi.spyOn(tirelireApi, 'questions').mockResolvedValue({ questions: [question(4, [11, 12], { merchant_name: 'Relais Plerneuf', reason: 'naf_ambigu', suggestion: 'transport' }), question(5, [13], { merchant_name: 'Sarl Kerjean' })], total: 3 })
  vi.spyOn(tirelireApi, 'reglerCommercant').mockResolvedValue({ merchant: { id: 4, name: 'Relais Plerneuf', category: null, ambiguous: true, suggestion: 'transport', naf: '47.30Z', operations: 2 }, questions: 3 })
})
afterEach(() => { vi.restoreAllMocks(); tirelire.reinitialiser() })

describe('questions', () => {
  it('une carte à la fois : suggestion, catégorie fréquente, case cochée pour un commerçant ambigu, écran final', async () => {
    const repondre = vi.spyOn(tirelireApi, 'repondre').mockResolvedValue({ operation: operation(11), questions: 2 })
    const vue = monter('questions')
    const carte = await vue.findByRole('region', { name: 'Opération à confirmer' })
    expect(vue.getByText('1 sur 3')).toBeInTheDocument()
    expect(within(carte).getByRole('heading', { name: 'Relais Plerneuf' })).toBeInTheDocument()
    expect(n(within(carte).getByText(/€/).textContent)).toBe('10,11 €')
    await waitFor(() => expect(within(vue.getByRole('group', { name: 'C’était plutôt…' })).getAllByRole('button').map((b) => b.textContent)).toEqual(['Transport', 'Courses']))
    expect(vue.getByText('Ce commerce a plusieurs activités : transport ou courses ?')).toBeInTheDocument()
    const caseDemander = vue.getByRole('checkbox', { name: /Toujours me demander/ })
    expect(caseDemander).toBeChecked()
    await fireEvent.click(vue.getByRole('button', { name: 'Transport' }))
    await waitFor(() => expect(vue.getByText('2 sur 3')).toBeInTheDocument())
    expect(tirelireApi.reglerCommercant).toHaveBeenCalledWith(4, { ambiguous: true })
    expect(repondre).toHaveBeenLastCalledWith(11, { category: 'transport', scope: 'operation' })

    await fireEvent.click(vue.getByRole('checkbox', { name: /Toujours me demander/ }))
    expect(vue.getByText('Ta réponse vaudra pour toutes ses opérations')).toBeInTheDocument()
    await fireEvent.click(vue.getByRole('button', { name: 'Courses' }))
    await waitFor(() => expect(vue.getByText('3 sur 3')).toBeInTheDocument())
    expect(repondre).toHaveBeenLastCalledWith(12, { category: 'courses', scope: 'merchant' })

    expect(vue.getByRole('checkbox', { name: /Toujours me demander/ })).not.toBeChecked()
    await fireEvent.click(vue.getByRole('button', { name: 'Autre catégorie' }))
    await fireEvent.click(within(vue.getByRole('group', { name: 'Toutes les catégories' })).getByRole('button', { name: 'Loisirs' }))
    expect(await vue.findByRole('heading', { name: 'Tout est classé' })).toBeInTheDocument()
    expect(repondre).toHaveBeenLastCalledWith(13, { category: 'loisirs', scope: 'merchant' })
    expect(vue.getByText('3 réponses enregistrées. Novembre 2026 est à jour.')).toBeInTheDocument()
    expect(vue.getByRole('link', { name: 'Retour au mois' })).toHaveAttribute('href', '#/tirelire')
  })

  it('une réponse « tout le commerçant » saute ses autres opérations', async () => {
    vi.spyOn(tirelireApi, 'repondre').mockResolvedValue({ operation: operation(11), questions: 1 })
    const vue = monter('questions')
    await vue.findByText('1 sur 3')
    await fireEvent.click(vue.getByRole('checkbox', { name: /Toujours me demander/ }))
    await fireEvent.click(await vue.findByRole('button', { name: 'Transport' }))
    await waitFor(() => expect(vue.getByText('3 sur 3')).toBeInTheDocument())
    expect(within(vue.getByRole('region', { name: 'Opération à confirmer' })).getByRole('heading', { name: 'Sarl Kerjean' })).toBeInTheDocument()
  })
})

describe('détail d’une catégorie', () => {
  it('opérations par jour, puis changement de catégorie pour tout le commerçant', async () => {
    vi.spyOn(tirelireApi, 'historique').mockResolvedValue({ periods: [], known_through: null })
    const detail = vi.spyOn(tirelireApi, 'detail').mockResolvedValue({
      category: { key: 'courses', name: 'Courses', kind: 'depense' }, period: nov.period!, total: 41_200,
      operations: [operation(21, { counted_date: '2026-11-24', amount: 6_412 }), operation(22, { counted_date: '2026-11-18', merchant_name: 'Relais Plerneuf', merchant_id: 4, category_source: 'manuelle' })],
    })
    const classer = vi.spyOn(tirelireApi, 'classer').mockResolvedValue({ operation: operation(22), questions: 0 })
    const vue = monter('categorie', 'courses', 'periode=2026-11-01')
    expect(await vue.findByRole('heading', { level: 1, name: 'Courses' })).toBeInTheDocument()
    expect(detail).toHaveBeenCalledWith('courses', '2026-11-01')
    expect(n(vue.getByText(/des dépenses/).textContent)).toBe('74 % des dépenses')
    expect(vue.getAllByRole('heading', { level: 2 }).map((h) => h.textContent)).toEqual(['Mardi 24', 'Mercredi 18'])
    const op = vue.getByRole('button', { name: /Relais Plerneuf/ })
    expect(op).toHaveTextContent('confirmé par toi')
    await fireEvent.click(op)
    expect(op).toHaveAttribute('aria-expanded', 'true')
    await fireEvent.click(vue.getByRole('radio', { name: 'Tout « Relais Plerneuf »' }))
    await fireEvent.click(within(vue.getByRole('group', { name: 'Nouvelle catégorie' })).getByRole('button', { name: 'Transport' }))
    expect(classer).toHaveBeenCalledWith(22, { category: 'transport', scope: 'merchant' })
    await waitFor(() => expect(detail).toHaveBeenCalledTimes(2))
    expect(vue.getByRole('link', { name: 'Retour au mois' })).toHaveAttribute('href', '#/tirelire/mois/2026-11-01')
  })
})
