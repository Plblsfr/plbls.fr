import { describe, expect, it } from 'vitest'
import '../../plbls/src/services'
import { contenuPartage, lienPartage, sansLienPartage } from './partage'

const id = '0f8fad5b-d9cb-469f-a165-70867728950e'

describe('message de partage', () => {
  it('se relit depuis le texte envoyé, qui garde sa phrase', () => {
    const texte = contenuPartage('album', id, 'Vacances\nd’été')
    expect(lienPartage(texte)).toEqual({ genre: 'album', id })
    expect(sansLienPartage(texte)).toMatch(/^Je t’ai partagé .* : Vacances d’été$/)
  })
  it('laisse les autres liens tranquilles', () => {
    expect(lienPartage(`https://exemple.fr/#/pellicule/photo/${id}`)).toBeNull()
    expect(lienPartage(`#/griffon/note/${id}`)).toBeNull()
    expect(lienPartage('bonjour')).toBeNull()
  })
})
