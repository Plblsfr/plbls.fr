import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { api } from './api'

const fetchMock = vi.fn()

beforeEach(() => { vi.stubGlobal('fetch', fetchMock) })
afterEach(() => { fetchMock.mockReset(); vi.unstubAllGlobals() })

describe('appels d’administration', () => {
  it('parle à aegis pour les droits, à Tanière pour les signalements', async () => {
    fetchMock.mockImplementation(async () => new Response(null, { status: 204 }))
    await api.acces('PUT', '/accounts/kc-lea/suspension')
    await api.signalements({ status: 'new', q: '' })
    await api.supprimerSignalement('s1')
    expect(fetchMock.mock.calls.map((c) => [String(c[0]), c[1].method])).toEqual([
      ['/api/aegis/v1/admin/accounts/kc-lea/suspension', 'PUT'],
      ['/api/admin/signalements?status=new', 'GET'],
      ['/api/admin/signalements/s1', 'DELETE'],
    ])
  })
})
