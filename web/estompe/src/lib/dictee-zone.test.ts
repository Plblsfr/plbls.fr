import { describe, expect, it } from 'vitest'
import { Echantillonneur } from './dictee-echantillons'
import { ZoneDictee } from './dictee-zone'

describe('zone de dictée', () => {
  it('remplace le texte dicté au curseur, avec les espaces utiles', () => {
    const z = new ZoneDictee('Salut Marc', 5)
    expect(z.ecrire('Salut Marc', 'à')).toEqual({ texte: 'Salut à Marc', curseur: 7 })
    expect(z.ecrire('Salut à Marc', 'à toi')).toEqual({ texte: 'Salut à toi Marc', curseur: 11 })
    expect(new ZoneDictee('ab', 1).ecrire('ab', 'x')?.texte).toBe('a x b')
  })

  it('remplace la sélection et n’écrit rien tant que rien n’est dit', () => {
    const z = new ZoneDictee('un deux', 3, 7)
    expect(z.ecrire('un deux', 'trois')?.texte).toBe('un trois')
    expect(new ZoneDictee('un', 2).ecrire('un', '')?.texte).toBe('un')
  })

  it('suit ce qui est tapé avant et après, et s’arrête si le texte dicté est retouché', () => {
    const z = new ZoneDictee('', 0)
    z.ecrire('', 'bon')
    expect(z.ecrire('Ah bon', 'bonjour')?.texte).toBe('Ah bonjour')
    expect(z.ecrire('Ah bonjour !', 'bonjour Léa')?.texte).toBe('Ah bonjour Léa !')
    expect(z.ecrire('Ah bonjur Léa !', 'bonjour Léa et')).toBeNull()
    expect(new ZoneDictee('', 0).ecrire('', 'a')?.texte).toBe('a')
  })

  it('s’arrête quand le message est parti', () => {
    const z = new ZoneDictee('', 0)
    z.ecrire('', 'bonjour')
    expect(z.ecrire('', 'bonjour à')).toBeNull()
  })
})

describe('échantillonneur', () => {
  it.each([48000, 44100, 16000])('ramène %i Hz à 16 kHz sans perte entre les blocs', (taux) => {
    const e = new Echantillonneur(taux)
    const sortie: number[] = []
    for (let bloc = 0; bloc * 128 < taux; bloc++) sortie.push(...e.convertir(Float32Array.from({ length: 128 }, (_, i) => Math.sin((2 * Math.PI * 200 * (bloc * 128 + i)) / taux))))
    expect(Math.abs(sortie.length - 16000)).toBeLessThan(50)
    const ecart = Math.max(...sortie.slice(2).map((v, i) => Math.abs(v - sortie[i + 1])))
    expect(ecart).toBeLessThan(32767 * 0.09)
    expect(Math.max(...sortie)).toBeGreaterThan(32000)
  })
})
