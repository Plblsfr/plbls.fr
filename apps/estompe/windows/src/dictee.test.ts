import { describe, expect, it, vi } from 'vitest'
import { dicteeWindows, type EvenementDictee } from './dictee'

const rappels = () => ({ partiel: vi.fn(), final: vi.fn(), fin: vi.fn() })

function banc(session = 2) {
  let rappel: ((e: EvenementDictee) => void) | null = null
  const oublier = vi.fn()
  const ecoute = vi.fn(async (_nom: string, r: (e: EvenementDictee) => void) => { rappel = r; return oublier })
  const appel = vi.fn(async (cmd: string) => {
    if (cmd === 'dictee_demarrer') { rappel?.({ type: 'partiel', texte: 'avant', session }); return session }
    if (cmd === 'dictee_disponible') return true
    return undefined
  })
  return { appel, ecoute, oublier, emettre: (e: EvenementDictee) => rappel?.(e) }
}

describe('dictée Windows', () => {
  it('ignore les évènements d’une autre session et garde ceux arrivés avant la réponse', async () => {
    const b = banc()
    const d = dicteeWindows(b.appel as never, b.ecoute)
    expect(await d.disponible('fr-FR')).toBe(true)
    const r = rappels()
    const stop = await d.demarrer('fr-FR', r)
    expect(b.appel).toHaveBeenCalledWith('dictee_demarrer', { langue: 'fr-FR' })
    b.emettre({ type: 'fin', texte: '', session: 1 })
    b.emettre({ type: 'final', texte: 'bonjour', session: 2 })
    await stop()
    expect(b.appel).toHaveBeenCalledWith('dictee_arreter')
    b.emettre({ type: 'fin', texte: 'Le micro n’est pas disponible.', session: 2 })
    expect(r.partiel).toHaveBeenCalledWith('avant')
    expect(r.final).toHaveBeenCalledWith('bonjour')
    expect(r.fin).toHaveBeenCalledTimes(1)
    expect(r.fin).toHaveBeenCalledWith('Le micro n’est pas disponible.')
    expect(b.oublier).toHaveBeenCalled()
  })

  it('rejette si le démarrage est refusé et n’est pas disponible si la commande échoue', async () => {
    const oublier = vi.fn()
    const appel = vi.fn(async () => { throw 'Aucune reconnaissance vocale française' })
    const d = dicteeWindows(appel as never, async () => oublier)
    await expect(d.demarrer('fr-FR', rappels())).rejects.toThrow('Aucune reconnaissance vocale française')
    expect(oublier).toHaveBeenCalled()
    expect(await d.disponible('fr-FR')).toBe(false)
  })
})
