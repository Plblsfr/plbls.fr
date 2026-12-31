import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { isoler, requestAt, setClientPlatform, setTokenProvider, setUnauthorizedHandler } from '../http'
import { config } from '../lib/config'
import { adresseServeur, duCompte, lireServeur, retenirServeur, trouverServeur } from './serveur'

const avant = { ...config }
const repond = (corps: unknown, status = 200) => vi.stubGlobal('fetch', vi.fn(async () => new Response(JSON.stringify(corps), { status, headers: { 'Content-Type': 'application/json' } })))

beforeEach(() => {
  localStorage.clear()
  config.apiUrl = 'https://api.exemple.fr/estompe'
  config.keycloakIssuer = 'https://comptes.exemple.fr/realms/x'
})
afterEach(() => { Object.assign(config, avant); vi.unstubAllGlobals() })

describe('adresse du serveur', () => {
  it('ajoute https et retire ce qui dépasse', () => {
    expect(adresseServeur(' films.exemple.org/entracte/ ')).toBe('https://films.exemple.org/entracte')
    expect(adresseServeur('https://films.exemple.org/?a=1#b')).toBe('https://films.exemple.org')
  })
  it.each(['http://films.exemple.org', 'javascript:alert(1)', 'https://moi:secret@films.exemple.org', 'films', ''])('refuse « %s »', (saisie) => {
    expect(() => adresseServeur(saisie)).toThrow()
  })
})

describe('trouver le serveur', () => {
  it('retient l’adresse des comptes annoncée', async () => {
    repond({ issuer: 'https://comptes.exemple.org/realms/films/' })
    const s = await trouverServeur('films.exemple.org')
    expect(s).toEqual({ url: 'https://films.exemple.org', issuer: 'https://comptes.exemple.org/realms/films' })
    retenirServeur(s)
    expect(lireServeur()).toEqual(s)
    expect(vi.mocked(fetch).mock.calls[0]).toMatchObject(['https://films.exemple.org/connexion', { credentials: 'omit' }])
  })
  it('refuse un serveur étranger qui réclame un compte Plbls', async () => {
    repond({ issuer: 'https://comptes.exemple.fr/realms/autre' })
    await expect(trouverServeur('films.exemple.org')).rejects.toThrow('Par sécurité')
  })
  it('accepte le serveur de Plbls, reconnu à son adresse', async () => {
    repond({ issuer: 'https://comptes.exemple.fr/realms/x' })
    const s = await trouverServeur('api.exemple.fr/entracte')
    expect(duCompte(s.url)).toBe(true)
    expect(duCompte('https://api.exemple.fr.pirate.org')).toBe(false)
    expect(duCompte('')).toBe(false)
  })
  it.each([[{ issuer: 'http://comptes.exemple.org' }, 200], [{}, 200], [{ issuer: 'https://comptes.exemple.org' }, 404]])('refuse la réponse %j (%i)', async (corps, status) => {
    repond(corps, status)
    await expect(trouverServeur('films.exemple.org')).rejects.toThrow('Aucun serveur Entracte')
  })
  it('ignore un réglage abîmé', () => {
    localStorage.setItem('entracte.serveur', '{"url":"http://films.exemple.org","issuer":"x"}')
    expect(lireServeur()).toBeNull()
  })
})

describe('serveur isolé', () => {
  const perdue = vi.fn()
  beforeEach(() => { perdue.mockClear(); setTokenProvider(() => 'jeton-plbls'); setClientPlatform('android'); setUnauthorizedHandler(perdue) })
  afterEach(() => { setTokenProvider(null); setClientPlatform(''); setUnauthorizedHandler(null) })
  const envoye = () => { const init = vi.mocked(fetch).mock.calls[0][1]!; return { jeton: (init.headers as Record<string, string>).Authorization, credentials: init.credentials, entetes: Object.keys(init.headers!) } }

  it('ne reçoit que son propre jeton, sans cookie ni en-tête de Plbls', async () => {
    isoler('https://isole.exemple.org', () => 'jeton-films')
    repond({})
    await requestAt('https://isole.exemple.org', 'GET', '/me')
    expect(envoye()).toEqual({ jeton: 'Bearer jeton-films', credentials: 'omit', entetes: ['Authorization'] })
  })
  it('sans jeton, n’envoie rien plutôt que celui de Plbls, et son refus ne déconnecte pas de Plbls', async () => {
    isoler('https://isole.exemple.org', () => null)
    repond({ error: 'unauthorized' }, 401)
    await expect(requestAt('https://isole.exemple.org', 'GET', '/me')).rejects.toMatchObject({ status: 401 })
    expect(envoye().jeton).toBeUndefined()
    expect(perdue).not.toHaveBeenCalled()
  })
  it('les autres services gardent le jeton de Plbls', async () => {
    repond({})
    await requestAt('https://api.exemple.fr/estompe', 'GET', '/me')
    expect(envoye()).toMatchObject({ jeton: 'Bearer jeton-plbls', credentials: 'include' })
  })
})
