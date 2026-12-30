import { describe, expect, it, vi } from 'vitest'
import { ApiError } from '../../socle/http'
import type { ClientTirelire, Resume } from './api'
import { CATEGORIES, operation, periode, question, releve, resume } from './essais'
import { EtatTirelire } from './tirelire.svelte'
import { notify } from '../../socle/lib/ui'

const oct = resume(periode(2026, 10), [['courses', 39_800]])
const nov = resume(periode(2026, 11, { current: true, complete: false }), [['courses', 41_200]], { previous: { period: oct.period!, total: oct.total, difference: 1_400, change_bp: 351 }, questions: 3 })

function client(c: Partial<Record<keyof ClientTirelire, unknown>> = {}) {
  return {
    me: vi.fn(), comptes: vi.fn(async () => []), releves: vi.fn(async () => [releve(1)]), importer: vi.fn(), supprimer: vi.fn(async () => undefined), operation: vi.fn(),
    categories: vi.fn(async () => CATEGORIES), reglage: vi.fn(async () => ({ period: 'calendaire', start_day: null })), changerReglage: vi.fn(async (r) => r),
    periodes: vi.fn(async () => ({ periods: [nov.period!, oct.period!], known_through: '2026-11-26' })),
    resume: vi.fn(async (p?: string) => (p === '2026-10-01' ? oct : nov)), detail: vi.fn(), historique: vi.fn(), abonnements: vi.fn(),
    questions: vi.fn(async () => ({ questions: [question(4, [11, 12], { reason: 'naf_ambigu', suggestion: 'transport' }), question(5, [13])], total: 3 })),
    repondre: vi.fn(async () => ({ operation: operation(11), questions: 1 })), classer: vi.fn(async () => ({ operation: operation(11), questions: 0 })),
    reglerCommercant: vi.fn(async () => ({ merchant: {}, questions: 3 })), ...c,
  } as unknown as ClientTirelire & Record<string, ReturnType<typeof vi.fn>>
}

describe('état de Tirelire', () => {
  it('charge le résumé de la période et celui de la précédente pour les écarts', async () => {
    const api = client()
    const etat = new EtatTirelire(api)
    await etat.chargerResume()
    expect(api.resume).toHaveBeenNthCalledWith(1, undefined)
    expect(api.resume).toHaveBeenNthCalledWith(2, '2026-10-01')
    expect(etat.resume()?.period?.id).toBe('2026-11-01')
    expect(etat.resume('2026-11-01')).toBe(etat.resume())
    expect(etat.precedent(etat.resume())).toEqual(oct)
    expect(etat.compteQuestions).toBe(3)
    expect(etat.derniere?.id).toBe('2026-11-01')
    await etat.chargerResume('2026-10-01')
    expect(api.resume).toHaveBeenCalledTimes(2)
  })

  it('période inconnue : introuvable, pas une erreur', async () => {
    const etat = new EtatTirelire(client({ resume: vi.fn(async () => { throw new ApiError(404, 'not_found', '') }) }))
    await etat.chargerResume('2020-01-01')
    expect(etat.resumeAbsent).toBe(true)
    expect(etat.erreurResume).toBe('')
  })

  it('répond aux questions : case cochée, opération seule et marquage ; décochée, tout le commerçant', async () => {
    const api = client()
    const etat = new EtatTirelire(api)
    await etat.chargerQuestions()
    expect(etat.aFaire.map((c) => c.operation.id)).toEqual([11, 12, 13])
    expect(await etat.repondre(etat.aFaire[0], 'courses', true)).toBe(true)
    expect(api.reglerCommercant).toHaveBeenCalledWith(4, { ambiguous: true })
    expect(api.repondre).toHaveBeenLastCalledWith(11, { category: 'courses', scope: 'operation' })
    expect(etat.aFaire.map((c) => c.operation.id)).toEqual([12, 13])
    expect(etat.aFaire.map((c) => c.question.reason)).toEqual(['ambigu', 'introuvable'])
    await etat.repondre(etat.aFaire[0], 'transport', false)
    expect(api.repondre).toHaveBeenLastCalledWith(12, { category: 'transport', scope: 'merchant' })
    expect(api.reglerCommercant).toHaveBeenCalledTimes(1)
    await etat.repondre(etat.aFaire[0], 'loisirs', false)
    expect(api.repondre).toHaveBeenLastCalledWith(13, { category: 'loisirs', scope: 'merchant' })
    expect(etat.aFaire).toEqual([])
    expect(etat.repondues).toBe(3)
  })

  it('une réponse refusée garde la carte et dit pourquoi', async () => {
    const etat = new EtatTirelire(client({ repondre: vi.fn(async () => { throw new ApiError(500, 'internal', '') }) }))
    await etat.chargerQuestions()
    expect(await etat.repondre(etat.aFaire[0], 'courses', false)).toBe(false)
    expect(etat.aFaire).toHaveLength(3)
    expect(etat.erreurReponse).toBe('Tirelire est indisponible pour le moment.')
  })

  it('un changement de catégorie ou de réglage oublie les résumés', async () => {
    const api = client()
    const etat = new EtatTirelire(api)
    await etat.chargerResume()
    const v = etat.version
    await etat.reclasser(operation(11), 'transport', 'merchant')
    expect(api.classer).toHaveBeenCalledWith(11, { category: 'transport', scope: 'merchant' })
    expect(etat.resume()).toBeNull()
    expect(etat.version).toBe(v + 1)
    await etat.changerReglage({ period: 'jour', start_day: 5 })
    expect(api.changerReglage).toHaveBeenCalledWith({ period: 'jour', start_day: 5 })
    expect(api.periodes).toHaveBeenCalled()
  })

  it('« Annuler » remet la catégorie d’avant, pour une dépense seule et pour tout le commerçant', async () => {
    const annulable = vi.spyOn(notify, 'annulable').mockImplementation(() => {})
    const annuler = () => annulable.mock.lastCall![1]()
    const avant = operation(11, { merchant_id: 4, merchant_name: 'Relais', merchant_category: 'courses' })
    const api = client({ classer: vi.fn(async () => ({ operation: operation(11), before: avant, questions: 0 })) })
    const etat = new EtatTirelire(api)

    await etat.reclasser(avant, 'transport', 'operation')
    expect(annulable.mock.lastCall![0]).toBe('« Relais » rangée dans Transport.')
    await annuler()
    expect(api.classer).toHaveBeenLastCalledWith(11, { category: null, scope: 'operation' })
    expect(api.reglerCommercant).not.toHaveBeenCalled()

    await etat.reclasser(avant, 'transport', 'merchant')
    expect(annulable.mock.lastCall![0]).toBe('Relais : dépenses rangées dans Transport.')
    await annuler()
    expect(api.reglerCommercant).toHaveBeenLastCalledWith(4, { ambiguous: false, category: 'courses' })

    vi.mocked(api.classer).mockResolvedValue({ operation: operation(11), before: { ...avant, category: 'loisirs', category_source: 'manuelle' }, questions: 0 })
    await etat.reclasser(avant, 'transport', 'operation')
    await annuler()
    expect(api.classer).toHaveBeenLastCalledWith(11, { category: 'loisirs', scope: 'operation' })
    annulable.mockRestore()
  })

  it('comptes illisibles : rien ne se dit vide', async () => {
    const etat = new EtatTirelire(client({ releves: vi.fn(async () => []), comptes: vi.fn(async () => { throw new ApiError(503, 'x', '') }) }))
    await etat.ouvrir()
    expect(etat.charge).toBe(false)
    expect(etat.erreurComptes).toBe('Tirelire est indisponible pour le moment.')
  })

  it('l’import donne le nombre de questions et recharge relevés et périodes', async () => {
    const api = client({ importer: vi.fn(async () => ({ results: [{ file: 'x', status: 'imported', statement: releve(2) }, { file: 'y', status: 'rejected', error: { code: 'not_a_pdf', message: '' } }], questions: 4 })) })
    const etat = new EtatTirelire(api)
    await etat.importer([new File(['%PDF'], 'a.pdf'), new File(['x'], 'b.pdf')], { file_bytes: 8 << 20, upload_bytes: 32 << 20, files: 24 })
    expect(etat.issues.map((i) => [i.file, i.status])).toEqual([['a.pdf', 'imported'], ['b.pdf', 'rejected']])
    expect(etat.questionsImport).toBe(4)
    expect(etat.peutReessayer(etat.issues[1])).toBe(true)
    expect(api.releves).toHaveBeenCalled()
    expect(api.periodes).toHaveBeenCalled()
  })

  it('Tirelire injoignable : erreur des relevés', async () => {
    const etat = new EtatTirelire(client({ releves: vi.fn(async () => { throw new TypeError('Failed to fetch') }) }))
    await etat.ouvrir()
    expect(etat.erreur).toBe('Tirelire est injoignable. Vérifie ta connexion.')
    const r: Resume | null = etat.resume()
    expect(r).toBeNull()
  })
})
