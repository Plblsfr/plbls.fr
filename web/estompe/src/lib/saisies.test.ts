import { beforeEach, describe, expect, it } from 'vitest'
import { lireSaisie, Saisie } from './saisies.svelte'

describe('une saisie gardée hors de la page', () => {
  beforeEach(() => localStorage.clear())

  it('revient quand on rouvre le même élément, et se jette sur demande', () => {
    const a = new Saisie('note:1', { texte: '' })
    a.valeur.texte = 'Dix minutes de travail'
    a.garder()
    const b = new Saisie('note:1', { texte: '' })
    expect([b.repris, b.valeur.texte]).toEqual([true, 'Dix minutes de travail'])
    expect(new Saisie('note:2', { texte: '' }).repris).toBe(false)
    b.abandonner()
    expect([b.repris, b.valeur.texte, lireSaisie('note:1')]).toEqual([false, '', null])
  })

  it('ne garde rien quand rien n’a changé ou après l’enregistrement', () => {
    const a = new Saisie('note:1', 'reçu du serveur')
    a.garder()
    expect(lireSaisie('note:1')).toBeNull()
    a.valeur = 'modifié'
    a.garder()
    a.enregistree()
    a.garder()
    expect(lireSaisie('note:1')).toBeNull()
  })
})
