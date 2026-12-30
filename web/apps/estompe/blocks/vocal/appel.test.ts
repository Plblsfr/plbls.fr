import { describe, expect, it } from 'vitest'
import { etatAppel } from './appel'

const calme = { connexion: false, reconnexion: false, partage: false, sourd: false, muet: false, parle: true }

describe('etatAppel', () => {
  it('dit d’abord ce qui engage le plus', () => {
    expect(etatAppel(calme)).toBe('Ton micro est ouvert')
    expect(etatAppel({ ...calme, muet: true })).toBe('Ton micro est coupé')
    expect(etatAppel({ ...calme, muet: true, sourd: true })).toBe("Tu n'entends pas le salon")
    expect(etatAppel({ ...calme, muet: true, sourd: true, partage: true })).toBe('Tu partages ton écran')
    expect(etatAppel({ ...calme, partage: true, connexion: true })).toBe('Connexion…')
    expect(etatAppel({ ...calme, partage: true, reconnexion: true })).toBe('Reconnexion…')
  })

  it('ne parle pas de micro à qui ne peut qu’écouter', () => {
    expect(etatAppel({ ...calme, muet: true, parle: false })).toBe('Tu écoutes')
  })
})
