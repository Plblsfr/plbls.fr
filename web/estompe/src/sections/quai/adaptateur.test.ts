import { afterEach, describe, expect, it, vi } from 'vitest'
import { raisonEchec, surveillanceApi } from '@plbls/quai-ui'
import { ApiError } from '../../lib/api'
import { QUAI_URL, quaiApi } from './adaptateur'

describe('quai : adaptateur d’Estompe', () => {
  afterEach(() => vi.unstubAllGlobals())

  it('passe les appels de Quai par le client d’Estompe, avec la session', async () => {
    const appels: [string, string, unknown][] = []
    vi.stubGlobal('fetch', vi.fn(async (url: string, init: RequestInit) => {
      appels.push([init.method ?? 'GET', url, init.body ? JSON.parse(String(init.body)) : undefined])
      expect(init.credentials).toBe('include')
      return new Response(JSON.stringify({}), { status: 200, headers: { 'Content-Type': 'application/json' } })
    }))
    await quaiApi.me()
    await quaiApi.deployer('estompe web', 'v2')
    await quaiApi.abandonner()
    expect(appels).toEqual([
      ['GET', `${QUAI_URL}/me`, undefined],
      ['POST', `${QUAI_URL}/services/estompe%20web/deployments`, { tag: 'v2' }],
      ['DELETE', `${QUAI_URL}/vault/draft`, undefined],
    ])
  })

  it('ouvre les flux en direct par le client d’Estompe', async () => {
    vi.stubGlobal('fetch', vi.fn(async (url: string) => { expect(url).toBe(`${QUAI_URL}/services/web/logs/stream?tail=200`); return new Response('data: {}\n\n', { status: 200 }) }))
    const flux = await surveillanceApi.fluxLogs('web', { q: '', level: '', container: '' }, new AbortController().signal)
    expect(flux).toBeInstanceOf(ReadableStream)
  })

  it('remonte les erreurs d’Estompe telles que les écrans de Quai les lisent', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => new Response(JSON.stringify({ error: 'deployment_in_progress', message: 'un déploiement est en cours' }), { status: 409, headers: { 'Content-Type': 'application/json' } })))
    await expect(quaiApi.deployer('web', 'v2')).rejects.toBeInstanceOf(ApiError)
    expect(raisonEchec(new ApiError(502, 'channel_failed', 'HTTP 404'), 'L’envoi de test a échoué')).toBe('L’envoi de test a échoué : HTTP 404')
    expect(raisonEchec(new ApiError(413, 'too_large', 'x'), 'Échec')).toBe('Fichier trop gros (10 Mo maximum).')
  })
})
