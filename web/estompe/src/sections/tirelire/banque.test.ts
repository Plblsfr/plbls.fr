import { afterEach, describe, expect, it, vi } from 'vitest'
import { ApiError } from '../../socle/http'
import type { ClientTirelire, Compte, Liaison } from './api'
import { dansApp, etatBanque, filtrer, ibanCourt, ouvrirLien, premiereLecture, retourDe } from './banque'
import { CATEGORIES, releve } from './essais'
import { EtatTirelire } from './tirelire.svelte'

const liaison = (id: number, l: Partial<Liaison> = {}): Liaison => ({
  id, bank: 'Crédit Mutuel de Bretagne', country: 'FR', valid_until: '2027-05-30T00:00:00Z', state: 'active', synced_at: '2026-12-01T08:00:00Z', error: null, created_at: '2026-12-01T07:59:00Z',
  accounts: [{ id: 1, iban: 'FR7612345678901234567890123', name: 'Compte courant', synced_from: '2025-01-01', synced_through: '2026-12-01', operations: 42 }], ...l,
})

const compte = (c: Partial<Compte> = {}): Compte => ({ id: 1, bank: 'enablebanking', iban: 'FR76', bic: null, number: null, reference: null, holder: null, savings: false, name: '', link_id: 1, synced_from: null, synced_through: null, statements: 0, ...c })

function client(c: Partial<Record<keyof ClientTirelire, unknown>> = {}) {
  return {
    comptes: vi.fn(async () => []), releves: vi.fn(async () => []), categories: vi.fn(async () => CATEGORIES),
    periodes: vi.fn(async () => ({ periods: [], known_through: null })),
    liaisons: vi.fn(async () => ({ enabled: true, links: [liaison(1)] })),
    banques: vi.fn(async () => [{ name: 'Crédit Mutuel de Bretagne', country: 'FR', logo: null, bic: null, beta: false }]),
    lier: vi.fn(async () => ({ url: 'https://auth.enablebanking.com/ais/start?sessionid=a1' })),
    synchroniser: vi.fn(async (id: number) => ({ link: liaison(id, { synced_at: '2026-12-01T12:00:00Z' }), added: 3, questions: 2 })),
    delier: vi.fn(async () => undefined), ...c,
  } as unknown as ClientTirelire & Record<string, ReturnType<typeof vi.fn>>
}

describe('liaison bancaire', () => {
  afterEach(() => { vi.useRealTimers() })

  it('lit le retour de la banque', () => {
    expect(retourDe('banque=liee')).toBe('liee')
    expect(retourDe('periode=2026-11-01&banque=annulee')).toBe('annulee')
    expect(retourDe('banque=inconnue')).toBeNull()
    expect(retourDe(undefined)).toBeNull()
  })

  it('filtre les banques sans accents ni casse, abrège l’IBAN', () => {
    const b = (name: string) => ({ name, country: 'FR', logo: null, bic: null, beta: false })
    const liste = [b('Crédit Mutuel de Bretagne'), b('Boursorama'), b('Société Générale')]
    expect(filtrer(liste, 'credit').map((x) => x.name)).toEqual(['Crédit Mutuel de Bretagne'])
    expect(filtrer(liste, ' SOCIETE ').map((x) => x.name)).toEqual(['Société Générale'])
    expect(filtrer(liste, '')).toBe(liste)
    expect(ibanCourt('FR7612345678901234567890123')).toBe('FR76 •••• 0123')
    expect(ibanCourt('FR76')).toBe('FR76')
  })

  it('ouvre la banque dans l’onglet sur le web, par un lien dans les apps', () => {
    expect(dansApp('tauri.localhost')).toBe(true)
    expect(dansApp('estompe.plbls.fr')).toBe(false)
    expect(dansApp('localhost', 'tauri:')).toBe(true)
    const clic = vi.fn((e: Event) => e.preventDefault())
    document.addEventListener('click', clic)
    ouvrirLien('https://auth.enablebanking.com/ais/start', 'tauri.localhost')
    document.removeEventListener('click', clic)
    expect(clic).toHaveBeenCalledOnce()
    expect((clic.mock.calls[0][0].target as HTMLAnchorElement).href).toBe('https://auth.enablebanking.com/ais/start')
    expect(document.querySelectorAll('a[target="_blank"]').length).toBe(0)
  })

  it('un compte synchronisé suffit pour avoir des données, sans relevé', async () => {
    const etat = new EtatTirelire(client({ comptes: vi.fn(async () => [compte({ synced_through: '2026-12-01' })]) }))
    expect(etat.charge).toBe(false)
    await etat.ouvrir()
    expect(etat.charge).toBe(true)
    expect(etat.donnees).toBe(true)
    const vide = new EtatTirelire(client({ comptes: vi.fn(async () => [compte()]) }))
    await vide.ouvrir()
    expect(vide.donnees).toBe(false)
    const panne = new EtatTirelire(client({ comptes: vi.fn(async () => { throw new ApiError(500, 'internal', '') }) }))
    await panne.ouvrir()
    expect(panne.charge).toBe(false)
    expect(panne.erreurComptes).not.toBe('')
  })

  it('synchronise, met la liaison à jour et recharge les périodes', async () => {
    const api = client()
    const etat = new EtatTirelire(api)
    await etat.chargerLiaisons()
    const v = etat.version
    expect(await etat.synchroniser(1)).toBe(true)
    expect(api.synchroniser).toHaveBeenCalledWith(1)
    expect(etat.liaisons?.links[0].synced_at).toBe('2026-12-01T12:00:00Z')
    expect(etat.ajoutees).toBe(3)
    expect(etat.compteQuestions).toBe(2)
    expect(etat.version).toBeGreaterThan(v)
    expect(api.periodes).toHaveBeenCalled()
    expect(etat.synchro).toBeNull()
  })

  it('synchronisation refusée : message et liaisons relues', async () => {
    const api = client({ synchroniser: vi.fn(async () => { throw new ApiError(429, 'too_soon', '') }) })
    const etat = new EtatTirelire(api)
    expect(await etat.synchroniser(1)).toBe(false)
    expect(etat.erreurBanque).toBe('Déjà mis à jour il y a moins d’un quart d’heure.')
    expect(api.liaisons).toHaveBeenCalled()
  })

  it('relie une banque et rend le lien d’autorisation ; délie', async () => {
    const api = client()
    const etat = new EtatTirelire(api)
    expect(await etat.lier('Crédit Mutuel de Bretagne')).toBe('https://auth.enablebanking.com/ais/start?sessionid=a1')
    expect(api.lier).toHaveBeenCalledWith('Crédit Mutuel de Bretagne')
    await etat.chargerLiaisons()
    expect(await etat.delier(1)).toBe(true)
    expect(etat.liaisons?.links).toEqual([])
    expect(api.comptes).toHaveBeenCalled()
    const refus = new EtatTirelire(client({ lier: vi.fn(async () => { throw new ApiError(400, 'unknown_bank', '') }) }))
    expect(await refus.lier('X')).toBeNull()
    expect(refus.erreurBanque).toBe('Cette banque n’est plus proposée.')
  })

  it('après le retour de la banque, attend la première synchronisation', async () => {
    let n = 0
    const api = client({
      liaisons: vi.fn(async () => ({ enabled: true, links: [liaison(1, { synced_at: ++n > 2 ? '2026-12-01T08:00:00Z' : null })] })),
      releves: vi.fn(async () => [releve(1)]),
    })
    const etat = new EtatTirelire(api)
    await etat.attendrePremiereSynchro(5, 0)
    expect(api.liaisons).toHaveBeenCalledTimes(3)
    expect(api.periodes).toHaveBeenCalled()
  })
})

describe('accès à la banque et première lecture', () => {
  const jour = 86_400_000
  const maintenant = Date.parse('2026-12-25T12:00:00Z')
  const lien = (plus: Partial<Liaison> = {}): Liaison => ({ id: 1, bank: 'Ma Banque', country: 'FR', state: 'active', error: null, created_at: '2026-06-01T00:00:00Z', synced_at: '2026-12-24T00:00:00Z', valid_until: new Date(maintenant + 100 * jour).toISOString(), accounts: [{ id: 1, name: 'Courant', iban: 'FR76', synced_from: null, synced_through: '2026-11-20', operations: 12 }], ...plus })

  it('prévient dix jours avant la fin, puis dit depuis quand rien n’est lu', () => {
    expect(etatBanque([lien()], maintenant)).toBeNull()
    expect(etatBanque([lien({ valid_until: new Date(maintenant + 9 * jour).toISOString() })], maintenant)).toMatchObject({ fini: false, jour: '2027-01-03' })
    expect(etatBanque([lien({ state: 'expiree' })], maintenant)).toMatchObject({ fini: true, jour: '2026-11-20' })
    expect(etatBanque([lien({ valid_until: new Date(maintenant - jour).toISOString() })], maintenant)?.fini).toBe(true)
  })

  it('une banque reconnectée ne laisse pas l’ancienne alerte', () => {
    expect(etatBanque([lien({ state: 'expiree' }), lien({ id: 2 })], maintenant)).toBeNull()
  })

  it('en cours, prête ou ratée', () => {
    expect(premiereLecture([])).toBeNull()
    expect(premiereLecture([lien({ synced_at: null })])).toBe('en_cours')
    expect(premiereLecture([lien({ synced_at: null, error: 'rate_limited' })])).toBe('ratee')
    expect(premiereLecture([lien()])).toBe('prete')
  })
})
