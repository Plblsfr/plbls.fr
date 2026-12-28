import { describe, expect, it } from 'vitest'
import { lireIdee, signalementDe } from './atelier'

const image = new Blob(['x'], { type: 'image/jpeg' })
const idee = { titre: ' Accueil plus simple ', pourquoi: '', page: 'Accueil', adresse: '#/', vue: 'Ordinateur', changements: ['Texte changé', 3, ''], rapport: 'rapport', images: [image, 'faux', new Blob(['x'], { type: 'text/html' })] }

describe('idée venue de l’Atelier', () => {
  it('refuse ce qui n’a ni titre ni liste de changements', () => {
    for (const d of [null, 'texte', {}, { titre: ' ', changements: [] }, { titre: 'a', changements: 'b' }]) expect(lireIdee(d)).toBeNull()
  })

  it('ne garde que les textes et les images', () => {
    const i = lireIdee(idee)!
    expect(i.titre).toBe('Accueil plus simple')
    expect(i.changements).toEqual(['Texte changé'])
    expect(i.images).toEqual([image])
  })

  it('devient un signalement dans les limites du serveur', () => {
    const s = signalementDe(lireIdee({ ...idee, pourquoi: 'p'.repeat(9000), changements: Array(80).fill('é'.repeat(300)), rapport: '€'.repeat(90000) })!, ['f1'])
    expect(s).toMatchObject({ category: 'interface', file_ids: ['f1'], tech: { Page: 'Accueil' } })
    expect(s.description.length).toBeLessThanOrEqual(4000)
    expect(new TextEncoder().encode(s.logs!).length).toBeLessThanOrEqual(40000)
    expect(s.logs).not.toContain('\uFFFD')
  })
})
