import { describe, expect, it } from 'vitest'
import { surligner } from './rendu'

describe('extraits de recherche', () => {
  it('découpe un extrait surligné', () => {
    expect(surligner('les \u{e000}crêpes\u{e001} au \u{e000}lait\u{e001}')).toEqual([
      { texte: 'les ', trouve: false }, { texte: 'crêpes', trouve: true }, { texte: ' au ', trouve: false }, { texte: 'lait', trouve: true },
    ])
  })
})
