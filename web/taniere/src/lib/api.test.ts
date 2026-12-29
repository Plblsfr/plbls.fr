import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { API_URL } from '$plbls/lib/api'
import { api } from './api'

const fetchMock = vi.fn()
const json = (status: number) => new Response(null, { status })

beforeEach(() => { vi.stubGlobal('fetch', fetchMock) })
afterEach(() => { fetchMock.mockReset(); vi.unstubAllGlobals() })

describe('appels d’administration', () => {
  it("construit les routes des badges (pseudo encodé)", async () => {
    fetchMock.mockImplementation(async () => json(204))
    await api.grantBadge('b1', 'a/b c')
    await api.revokeBadge('b1', 'x')
    expect(fetchMock.mock.calls[0].slice(0, 2).map((x) => (typeof x === 'string' ? x.replace(API_URL, '') : x.method))).toEqual(['/admin/badges/b1/users/a%2Fb%20c', 'PUT'])
    expect(fetchMock.mock.calls[1][1].method).toBe('DELETE')
  })

  it("construit les routes de modification des badges", async () => {
    fetchMock.mockImplementation(async () => json(204))
    await api.updateBadge('b1', { name: 'N', color: '#000000', description: '', sort_order: 1 })
    await api.grantBadges('b1', ['a', 'b'])
    await api.deleteBadgeIcon('b1')
    const calls = fetchMock.mock.calls.map((c) => [String(c[0]).replace(API_URL, ''), c[1].method])
    expect(calls).toEqual([['/admin/badges/b1', 'PUT'], ['/admin/badges/b1/users', 'POST'], ['/admin/badges/b1/icon', 'DELETE']])
    expect(JSON.parse(fetchMock.mock.calls[1][1].body)).toEqual({ pseudos: ['a', 'b'] })
  })

  it("construit les routes de l'espace d'administration", async () => {
    fetchMock.mockImplementation(async () => json(204))
    await api.adminUsers('a b')
    await api.suspendUser('u1', true)
    await api.suspendUser('u1', false)
    await api.adminDeleteServer('s1')
    const calls = fetchMock.mock.calls.map((c) => [String(c[0]).replace(API_URL, ''), c[1].method])
    expect(calls).toEqual([
      ['/admin/users?q=a%20b', 'GET'],
      ['/admin/users/u1/suspension', 'PUT'],
      ['/admin/users/u1/suspension', 'DELETE'],
      ['/admin/servers/s1', 'DELETE'],
    ])
  })
})
