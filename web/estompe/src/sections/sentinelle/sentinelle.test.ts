import { cleanup, fireEvent, render } from '@testing-library/svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { router } from '../../lib/route.svelte'
import { sentinelleApi, type Anomalie, type Apercu, type Ligne } from './api'
import { phrase, resume, titre } from './phrases'
import SentinelleAdmin from './SentinelleAdmin.svelte'

const AT = '2026-12-28T10:00:00Z'
const anomalie = (plus: Partial<Anomalie> = {}): Anomalie => ({ id: 1, rule: 'refused', subject: '203.0.113.7', since: AT, last: AT, count: 45, active: true, ...plus })
const ligne = (plus: Partial<Ligne> = {}): Ligne => ({
  id: 9, at: AT, source: 'griffon', level: 'ERROR', target: 'requete', message: 'requête en échec', request: 'r1', method: 'GET', path: '/notes/1', route: '/notes/{id}',
  status: 500, duration_ms: 12.5, ip: '203.0.113.7', agent: 'Firefox', user: 'sub-1', details: null, ...plus,
})
const apercu = (plus: Partial<Apercu> = {}): Apercu => ({
  period: '24h', step: 900, anomalies: [anomalie()], points: [{ at: AT, errors: 1, refused: 45 }], errors: [{ source: 'griffon', text: 'GET /notes/{id} 500', count: 1, last: AT }],
  services: [{ source: 'griffon', requests: 120, errors: 1, refused: 45, p95_ms: 30.2, last: AT }], ...plus,
})

describe('sentinelle', () => {
  beforeEach(() => { location.hash = '#/admin/sentinelle' })
  afterEach(() => { cleanup(); vi.restoreAllMocks() })

  it('résume les anomalies en cours', () => {
    expect(titre([])).toBe('Rien d’anormal')
    expect(titre([anomalie({ active: false })])).toBe('Rien d’anormal')
    expect(titre([anomalie(), anomalie()])).toBe('2 anomalies en cours')
    expect(phrase(anomalie({ rule: 'errors', subject: 'regie' }))).toMatchObject({ titre: 'Régie répond par des erreurs', filtres: { source: 'regie', level: 'ERROR' } })
    expect(resume(ligne())).toBe('GET /notes/1 500')
    expect(resume(ligne({ target: 'panique', message: 'panicked' }))).toBe('panicked')
  })

  it('« Voir » filtre le journal, la suite s’ajoute et un filtre se retire', async () => {
    vi.spyOn(sentinelleApi, 'apercu').mockResolvedValue(apercu())
    const journal = vi.spyOn(sentinelleApi, 'journal').mockImplementation(async (f) => ({ more: !f.before, logs: [ligne({ id: f.before ? 8 : 9 })] }))
    const page = render(SentinelleAdmin)
    await vi.waitFor(() => expect(page.getByRole('status').textContent).toBe('1 anomalie en cours'))
    await fireEvent.click(page.getByRole('button', { name: /^Voir les lignes : 203/ }))
    expect(router.parametre('ip')).toBe('203.0.113.7')
    await vi.waitFor(() => expect(journal.mock.lastCall?.[0]).toMatchObject({ ip: '203.0.113.7', source: '' }))
    await fireEvent.click(await page.findByRole('button', { name: 'Afficher la suite' }))
    await vi.waitFor(() => expect(page.container.querySelectorAll('details')).toHaveLength(2))
    expect(journal.mock.lastCall?.[0]).toMatchObject({ ip: '203.0.113.7', before: '9' })
    await fireEvent.click(page.getByRole('button', { name: /^Retirer le filtre Adresse/ }))
    expect(router.parametre('ip')).toBe('')
  })

  it('dit quand aucun service n’a encore envoyé de journaux', async () => {
    vi.spyOn(sentinelleApi, 'apercu').mockResolvedValue(apercu({ services: [], anomalies: [], errors: [] }))
    const page = render(SentinelleAdmin)
    await page.findByText('Aucun service n’a encore envoyé ses journaux.')
  })
})
