import { describe, expect, it } from 'vitest'
import { versDoc, versMarkdown } from './schema'

const allerRetour = (md: string) => versMarkdown(versDoc(md))

describe('Markdown de Griffon', () => {
  it.each([
    ['titres et paragraphes', '# Titre\n\nUn **gras**, *italique*, ~~barré~~ et `code`.\n\n### Sous-titre'],
    ['liens entre notes', 'Voir [[Recettes]], [[Recettes|les recettes]] et [[Courses#lundi]].'],
    ['tags', '#projet en tête et #maison/travaux au milieu'],
    ['listes imbriquées', '- un\n  - deux\n    - trois\n- quatre'],
    ['liste numérotée', '1. premier\n2. second'],
    ['tâches et échéance', '- [ ] appeler 📅 2026-12-31\n- [x] fait'],
    ['citation', '> une citation\n> sur deux lignes'],
    ['encadré replié', '> [!astuce]- Titre\n> contenu **gras**\n>\n> - une puce'],
    ['encadré sans titre', '> [!danger]\n> attention'],
    ['code', '```rust\nfn main() {}\n```'],
    ['séparateur', 'avant\n\n---\n\naprès'],
    ['image jointe', '![photo](griffon:file/123)'],
    ['inclusion', '![[Autre note]]'],
    ['aperçu de lien', 'https://exemple.fr/page'],
    ['lien', '[site](https://exemple.fr) et <mailto:a@b.fr>'],
    ['tableau', '| a | b |\n| --- | --- |\n| 1 | 2 |'],
    ['html', '<div>\nbrut\n</div>'],
  ])('%s', (_, md) => {
    const sortie = allerRetour(md)
    expect(allerRetour(sortie)).toBe(sortie)
    expect(sortie).toMatchSnapshot()
  })

  it('lit les nœuds propres à Griffon', () => {
    const doc = versDoc('Voir [[Recettes|les recettes]] 📅 2026-01-02\n\n> [!info]+ Titre\n> corps\n\n![[Note]]\n\nhttps://ex.fr\n\n![a](griffon:file/1)')
    expect(doc.content?.map((n) => n.type)).toEqual(['paragraph', 'callout', 'inclusion', 'apercuLien', 'imageGriffon'])
    expect(doc.content?.[0].content?.find((n) => n.type === 'lienNote')?.attrs).toEqual({ cible: 'Recettes', libelle: 'les recettes' })
    expect(doc.content?.[0].content?.find((n) => n.type === 'echeance')?.attrs).toEqual({ date: '2026-01-02' })
    expect(doc.content?.[1].attrs).toEqual({ genre: 'info', titre: 'Titre', repli: '+' })
  })

  it('écrit le texte sans échappement inutile', () => {
    const md = 'a < b > c & d, #mot_clé, 3*4 et [crochets]'
    expect(allerRetour(md)).toBe('a < b > c & d, #mot_clé, 3\\*4 et \\[crochets\\]')
  })

  it('une adresse dans une liste reste un lien', () => {
    const doc = versDoc('- https://ex.fr\n- ![[Note]]')
    expect(JSON.stringify(doc)).not.toMatch(/apercuLien|inclusion/)
    expect(versMarkdown(doc)).toBe('- https://ex.fr\n- ![[Note]]')
  })
})
