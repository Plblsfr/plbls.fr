import { beforeEach, describe, expect, it, vi } from 'vitest'

type Options = { action?: { label: string; run: () => void }; onclose?: () => void }
const poses = vi.hoisted(() => ({ n: 0, ouverts: new Map<number, { texte: string; genre: string; duree: number; options: Options }>() }))
vi.mock('../vendor/plbls-ui/plbls-ui.esm.min.js', () => ({
  toast: {
    show: (texte: string, genre: string, duree: number, options: Options) => { poses.ouverts.set(++poses.n, { texte, genre, duree, options }); return poses.n },
    remove: (id: number) => { const p = poses.ouverts.get(id); poses.ouverts.delete(id); p?.options.onclose?.() },
  },
}))

import { ApiError } from '../../apps/estompe/lib/api'
import { toast } from '../vendor/plbls-ui/plbls-ui.esm.min.js'
import { messageOf, notify } from './ui'

const ouverts = () => [...poses.ouverts.values()]
const fermerTout = () => { while (poses.ouverts.size) toast.remove([...poses.ouverts.keys()][0]) }
beforeEach(fermerTout)

describe('messages courts', () => {
  it('une erreur reste, une annonce passe', () => {
    notify.fail('Fichier refusé.')
    notify.ok('Enregistré.')
    expect(ouverts().map((p) => [p.genre, p.duree > 0])).toEqual([['erreur', false], ['succes', true]])
  })
  it('une panne ne se dit qu’une fois, même si dix actions échouent', () => {
    for (let i = 0; i < 10; i++) notify.error(new ApiError(503, 'http_503', ''), `Action ${i} impossible`)
    expect(ouverts()).toHaveLength(1)
    expect(ouverts()[0].texte).toContain('Action 9 impossible')
  })
  it('un refus de Coolify dit sa raison', () => {
    const e = new ApiError(502, 'coolify', 'Jeton limité.')
    notify.error(e, 'Action impossible')
    expect(ouverts()[0].texte).toBe('Jeton limité.')
    expect(messageOf(e, 'Panne')).toBe('Jeton limité.')
  })
  it('valide quand le message se ferme tout seul, une seule fois', () => {
    const annuler = vi.fn(), valider = vi.fn()
    notify.annulable('Marqué comme lu.', annuler, valider)
    expect(valider).not.toHaveBeenCalled()
    fermerTout()
    expect(valider).toHaveBeenCalledTimes(1)
    expect(annuler).not.toHaveBeenCalled()
  })
  it('« Annuler » n’envoie jamais ce qui était en attente', async () => {
    const annuler = vi.fn(), valider = vi.fn()
    notify.annulable('Marqué comme lu.', annuler, valider)
    ouverts()[0].options.action!.run()
    fermerTout()
    await vi.waitFor(() => expect(annuler).toHaveBeenCalledTimes(1))
    expect(valider).not.toHaveBeenCalled()
  })
  it('valide quand l’app se ferme avant la fin du message, une seule fois', () => {
    const valider = vi.fn()
    notify.annulable('Marqué comme lu.', () => {}, valider)
    notify.annulable('Rangé.', () => {})
    window.dispatchEvent(new Event('pagehide'))
    window.dispatchEvent(new Event('pagehide'))
    expect(valider).toHaveBeenCalledTimes(1)
    expect(ouverts().map((p) => p.texte)).toEqual(['Rangé.'])
  })
  it('dit quand « Annuler » n’a pas marché', async () => {
    notify.annulable('Rangé.', () => Promise.reject(new ApiError(503, 'http_503', '')))
    ouverts()[0].options.action!.run()
    await vi.waitFor(() => expect(ouverts().some((p) => p.genre === 'erreur' && p.texte.includes('Annuler'))).toBe(true))
  })
})
