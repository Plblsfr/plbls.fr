import { describe, expect, it, vi } from 'vitest'
import { dicteeAndroid, type PontDictee } from './dictee'

const rappels = () => ({ partiel: vi.fn(), final: vi.fn(), fin: vi.fn() })

describe('dictée Android', () => {
  it('n’est pas disponible sans le pont natif', async () => {
    expect(await dicteeAndroid(() => undefined, {}).disponible('fr-FR')).toBe(false)
  })

  it('relaie les évènements du natif puis arrête', async () => {
    const fenetre: { __griffonDictee?: (e: { type: 'partiel' | 'final' | 'fin'; texte: string }) => void } = {}
    const pont: PontDictee = { dicteeDisponible: () => true, dicteeDemarrer: vi.fn(() => ''), dicteeArreter: vi.fn() }
    const d = dicteeAndroid(() => pont, fenetre)
    expect(await d.disponible('fr-FR')).toBe(true)
    const r = rappels()
    const stop = await d.demarrer('fr-FR', r)
    expect(pont.dicteeDemarrer).toHaveBeenCalledWith('fr-FR')
    fenetre.__griffonDictee?.({ type: 'partiel', texte: 'bonj' })
    fenetre.__griffonDictee?.({ type: 'final', texte: 'bonjour' })
    await stop()
    expect(pont.dicteeArreter).toHaveBeenCalled()
    fenetre.__griffonDictee?.({ type: 'fin', texte: '' })
    expect(r.partiel).toHaveBeenCalledWith('bonj')
    expect(r.final).toHaveBeenCalledWith('bonjour')
    expect(r.fin).toHaveBeenCalledWith(undefined)
    expect(fenetre.__griffonDictee).toBeUndefined()
  })

  it('rejette avec la raison du refus et transmet une erreur de fin', async () => {
    const fenetre: { __griffonDictee?: (e: { type: 'partiel' | 'final' | 'fin'; texte: string }) => void } = {}
    const refus: PontDictee = { dicteeDisponible: () => true, dicteeDemarrer: () => 'Autorise le micro, puis réessaie.', dicteeArreter: () => {} }
    await expect(dicteeAndroid(() => refus, fenetre).demarrer('fr-FR', rappels())).rejects.toThrow('Autorise le micro')
    expect(fenetre.__griffonDictee).toBeUndefined()
    const ok: PontDictee = { ...refus, dicteeDemarrer: () => '' }
    const r = rappels()
    await dicteeAndroid(() => ok, fenetre).demarrer('fr-FR', r)
    fenetre.__griffonDictee?.({ type: 'fin', texte: 'Le micro n’est pas disponible.' })
    expect(r.fin).toHaveBeenCalledWith('Le micro n’est pas disponible.')
  })
})
