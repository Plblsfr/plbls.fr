import { afterEach, describe, expect, it, vi } from 'vitest'
import { adminApi, lecturesDe } from './api'

const fetchMock = vi.fn()
vi.stubGlobal('fetch', fetchMock)
afterEach(() => fetchMock.mockReset())
const json = (status: number, corps?: unknown) => new Response(corps === undefined ? null : JSON.stringify(corps), { status, headers: { 'Content-Type': 'application/json' } })
const appels = () => fetchMock.mock.calls.map((c) => `${c[1].method} ${c[0]}${c[1].body ? ` ${c[1].body}` : ''}`)

describe('administration des stats', () => {
  it('vise les routes d’administration', async () => {
    fetchMock.mockImplementation(async () => json(200, {}))
    await adminApi.effacer('kc/camille')
    await adminApi.personnes()
    await adminApi.totaux('month', '2026-11-18')
    await adminApi.journal()
    await adminApi.journal(42)
    await adminApi.trophees()
    await adminApi.catalogue()
    await adminApi.creer({ key: 'k', name: 'N', description: 'D', icon: 'film', kind: 'exploit', exploit: 'long_appel' })
    await adminApi.modifier(6, { active: false })
    const admin = lecturesDe('kc camille')
    await admin.usage('week', '2026-11-18')
    await admin.trophees()
    await admin.recap(12)
    expect(appels()).toEqual([
      'DELETE /admin/people/kc%2Fcamille/data {"confirm":"EFFACER"}', 'GET /admin/people', 'GET /admin/totals?period=month&date=2026-11-18', 'GET /admin/audit?limit=50', 'GET /admin/audit?limit=50&before=42', 'GET /admin/trophies', 'GET /admin/catalogue',
      'POST /admin/trophies {"key":"k","name":"N","description":"D","icon":"film","kind":"exploit","exploit":"long_appel"}', 'PATCH /admin/trophies/6 {"active":false}',
      'GET /admin/people/kc%20camille/usage?period=week&date=2026-11-18', 'GET /admin/people/kc%20camille/trophies', 'GET /admin/people/kc%20camille/recaps/12',
    ])
  })
})

