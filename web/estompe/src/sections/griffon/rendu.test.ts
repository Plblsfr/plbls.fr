import { describe, expect, it } from 'vitest'
import { preparer, rendreBloc, rendreBrut, rendreEnLigne, surligner } from './rendu'

describe('rendu en ligne', () => {
  it('liens de notes, alias et tags, hors code', () => {
    expect(preparer('voir [[Plan#Étape|le plan]] #Maison `#code [[x]]`')).toBe('voir [le plan](#/griffon/lien/Plan) [#Maison](#/griffon/tag/maison) `#code [[x]]`')
    expect(preparer('a#b [[ ]] [[a [[b]]')).toBe('a#b [[ ]] [[a [b](#/griffon/lien/b)')
  })

  it('assainit et ouvre les liens externes dans une autre fenêtre', () => {
    const html = rendreEnLigne('**gras** <img src=x onerror=alert(1)> [x](javascript:alert(1)) [site](https://a.fr) [[Note]]')
    expect(html).toContain('<strong>gras</strong>')
    expect(html).not.toContain('<img')
    expect(html).not.toContain('javascript:')
    expect(html).toContain('<a href="https://a.fr" target="_blank" rel="noopener noreferrer nofollow">site</a>')
    expect(html).toContain('<a class="grf-lien" href="#/griffon/lien/Note">Note</a>')
  })

  it('marque les liens vers une note absente', () => {
    const html = rendreEnLigne('[[Existe]] [[Absente]]', (t) => t === 'Existe')
    expect(html).toContain('class="grf-lien" href="#/griffon/lien/Existe"')
    expect(html).toContain('class="grf-lien grf-absent" href="#/griffon/lien/Absente"')
  })

  it('garde les retours à la ligne d’un paragraphe', () => {
    expect(rendreBloc('a\nb')).toBe('a<br>b')
  })

  it('rend un tableau et neutralise le HTML brut', () => {
    const html = rendreBrut('| a | b |\n|---|---|\n| 1 | <script>x</script> |')
    expect(html).toContain('<table>')
    expect(html).toContain('<td>1</td>')
    expect(html).not.toContain('<script')
  })

  it('découpe un extrait surligné', () => {
    expect(surligner('les \u{e000}crêpes\u{e001} au \u{e000}lait\u{e001}')).toEqual([
      { texte: 'les ', trouve: false }, { texte: 'crêpes', trouve: true }, { texte: ' au ', trouve: false }, { texte: 'lait', trouve: true },
    ])
  })
})
