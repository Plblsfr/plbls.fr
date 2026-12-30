import { describe, expect, it } from 'vitest'
import { enumerer, gameOfName, phraseVocal, pseudoPropose } from './format'

describe('gameOfName', () => {
  it('retrouve le jeu dans le nom d\'un clip, avec des espaces ou des traits bas', () => {
    expect(['Counter-Strike 2 2026-12-25 03-31-45.mp4', 'Counter-Strike_2_2026-12-25_03-31-45.mp4', 'Hades 2026-12-25 03-31-45 (montage).mp4'].map(gameOfName)).toEqual(['Counter-Strike 2', 'Counter-Strike 2', 'Hades'])
  })
  it('ne reconnaît rien dans un autre fichier', () => {
    expect(['vacances.mp4', 'Hades 2026-12-25 03-31-45.png', 'Doublé sur le pont.mp4'].map(gameOfName)).toEqual(['', '', ''])
  })
})

describe('phraseVocal', () => {
  it('ne dit rien quand personne n\'est en vocal', () => {
    expect(phraseVocal([])).toBe('')
    expect(phraseVocal([{ nom: 'Le bar', pseudos: [] }])).toBe('')
  })
  it('nomme les personnes d\'un seul salon occupé', () => {
    expect(phraseVocal([{ nom: 'Le bar', pseudos: ['Timoté'] }])).toBe('Timoté est dans Le bar')
    expect(phraseVocal([{ nom: 'Le bar', pseudos: ['Timoté', 'Plbls'] }, { nom: 'Jeux', pseudos: [] }])).toBe('Timoté et Plbls sont dans Le bar')
    expect(phraseVocal([{ nom: 'Le bar', pseudos: ['a', 'b', 'c'] }])).toBe('a, b et c sont dans Le bar')
    expect(phraseVocal([{ nom: 'Le bar', pseudos: ['a', 'b', 'c', 'd'] }])).toBe('4 personnes sont dans Le bar')
  })
  it('compte les personnes quand plusieurs salons sont occupés', () => {
    expect(phraseVocal([{ nom: 'A', pseudos: ['a'] }, { nom: 'B', pseudos: ['b', 'c'] }])).toBe('3 personnes en vocal')
  })
})

it('énumère des noms en français', () => {
  expect(enumerer([])).toBe('')
  expect(enumerer(['Léa'])).toBe('Léa')
  expect(enumerer(['Léa', 'Tom'])).toBe('Léa et Tom')
  expect(enumerer(['Léa', 'Tom', 'Zoé'])).toBe('Léa, Tom et Zoé')
  expect(enumerer(['Léa', 'Tom', 'Zoé', 'Ali'])).toBe('Léa, Tom et 2 autres')
})

describe('pseudoPropose', () => {
  it('rend un prénom acceptable par le serveur', () => {
    expect(pseudoPropose('Élise')).toBe('Elise')
    expect(pseudoPropose(' Marie Claire ')).toBe('Marie-Claire')
    expect(pseudoPropose('N’Golo')).toBe('NGolo')
    expect(pseudoPropose('Cœur de lion')).toBe('Coeur-de-lion')
    expect(pseudoPropose('Anne-Charlotte de La Tour')).toHaveLength(20)
  })
  it('ne propose rien quand il ne reste pas trois caractères', () => {
    expect(pseudoPropose('愛')).toBe('')
    expect(pseudoPropose('É é')).toBe('E-e')
    expect(pseudoPropose('Éa')).toBe('')
  })
})
