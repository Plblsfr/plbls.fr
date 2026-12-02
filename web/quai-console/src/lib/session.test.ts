import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { CLE_JETON } from './jeton'
import { SessionConsole } from './session.svelte'
import { lireStatut, type StatutConsole } from './statut'

const JETON = `qc_${'0f'.repeat(32)}`
const ouverte = lireStatut({ open: true, reason: 'gateway_unreachable', message: 'ouverte', gateway: false, aegis: true, token: true })
const fermee = lireStatut({ open: false, reason: 'connected', message: 'console fermée', gateway: true, aegis: true, token: true })
const json = (corps: unknown, status = 200) => new Response(JSON.stringify(corps), { status, headers: { 'Content-Type': 'application/json' } })

function quai(reponse: (chemin: string, auth: string) => Response) {
  const appels: [string, string][] = []
  vi.stubGlobal('fetch', vi.fn(async (url: string, init: RequestInit) => {
    const auth = (init.headers as Record<string, string>).Authorization ?? ''
    appels.push([url, auth])
    return reponse(url, auth)
  }))
  return appels
}

const moi = (chemin: string) => (chemin === '/me' ? json({ sub: 'console', name: 'console locale', email: '', permissions: { read: true, operate: true, admin: true } }) : json({ status: 'ok', version: '1.2.3' }))

describe('console : session au jeton', () => {
  let session: SessionConsole
  let statut: StatutConsole
  beforeEach(() => { vi.useFakeTimers(); sessionStorage.clear(); statut = ouverte })
  afterEach(() => { session?.arreter(); vi.useRealTimers(); vi.unstubAllGlobals() })

  it('demande le jeton, l’envoie en Bearer et le garde dans l’onglet', async () => {
    const appels = quai(moi)
    session = new SessionConsole(async () => statut)
    await session.demarrer()
    expect(session.etat).toBe('connexion')
    expect(await session.connecter('pas un jeton')).toBe(false)
    expect(session.erreur).toContain('qc_')
    expect(await session.connecter(` ${JETON} `)).toBe(true)
    expect(session.etat).toBe('ouverte')
    expect(session.version).toBe('1.2.3')
    expect(appels).toContainEqual(['/me', `Bearer ${JETON}`])
    expect(sessionStorage.getItem(CLE_JETON)).toBe(JETON)
    session.oublier()
    expect(session.etat).toBe('connexion')
    expect(sessionStorage.getItem(CLE_JETON)).toBeNull()
  })

  it('reprend le jeton de l’onglet, et l’oublie quand Quai le refuse', async () => {
    sessionStorage.setItem(CLE_JETON, JETON)
    quai(moi)
    session = new SessionConsole(async () => statut)
    await session.demarrer()
    expect(session.etat).toBe('ouverte')
    vi.stubGlobal('fetch', vi.fn(async () => json({ error: 'unauthorized', message: 'jeton de console invalide' }, 401)))
    await expect(session.client.requete('GET', '/services')).rejects.toMatchObject({ status: 401 })
    expect(session.etat).toBe('connexion')
    expect(session.erreur).toContain('Jeton refusé')
    expect(sessionStorage.getItem(CLE_JETON)).toBeNull()
  })

  it('affiche la console fermée, puis se reconnecte seule quand elle rouvre', async () => {
    sessionStorage.setItem(CLE_JETON, JETON)
    quai(moi)
    statut = fermee
    session = new SessionConsole(async () => statut)
    await session.demarrer()
    expect(session.etat).toBe('fermee')
    expect(session.statut?.message).toBe('console fermée')
    statut = ouverte
    await vi.advanceTimersByTimeAsync(15_000)
    expect(session.etat).toBe('ouverte')
  })

  it('passe à l’écran fermé sur un refus console_closed, sans oublier le jeton', async () => {
    sessionStorage.setItem(CLE_JETON, JETON)
    quai(moi)
    session = new SessionConsole(async () => statut)
    await session.demarrer()
    vi.stubGlobal('fetch', vi.fn(async () => json({ error: 'console_closed', message: 'console fermée : la gateway et aegis répondent', reason: 'connected' }, 403)))
    await expect(session.client.requete('GET', '/services')).rejects.toMatchObject({ status: 403, code: 'console_closed' })
    expect(session.etat).toBe('fermee')
    expect(session.statut).toMatchObject({ open: false, reason: 'connected' })
    expect(sessionStorage.getItem(CLE_JETON)).toBe(JETON)
  })

  it('dit quand Quai ne répond pas', async () => {
    session = new SessionConsole(async () => { throw new TypeError('fetch failed') })
    await session.demarrer()
    expect(session.etat).toBe('connexion')
    expect(session.erreurStatut).toContain('tunnel SSH')
  })
})
