import { beforeEach, describe, expect, it } from 'vitest'
import { classer, clearRecentSearches, excerpt, highlightTerms, parForce, rang, recentSearches, rememberSearch, suggestions } from './search'

const ctx = { pseudos: ['Alice', 'Bob'], channels: ['général', 'jeux'], servers: ['Mon serveur'] }

describe('suggestions', () => {
  it('ne propose jamais de code à taper', () => {
    expect(suggestions('bonjour ap', ctx)).toEqual([])
    expect(suggestions('épi', ctx)).toEqual([])
  })
  it('propose les valeurs du filtre en cours', () => {
    expect(suggestions('truc de:al', ctx)).toEqual([{ label: 'Alice', insert: 'truc de:Alice ' }])
    expect(suggestions('dans:g', ctx)[0].insert).toBe('dans:#général ')
    expect(suggestions('serveur:mon', ctx)[0].insert).toBe('serveur:"Mon serveur" ')
    expect(suggestions('a:', ctx).map((s) => s.label)).toEqual(['fichier', 'image', 'vidéo', 'lien', 'sondage'])
  })
  it('ne propose rien pour une valeur complète, un mot exclu ou entre guillemets', () => {
    expect(suggestions('de:alice', ctx)).toEqual([])
    expect(suggestions('-de', ctx)).toEqual([])
    expect(suggestions('"de', ctx)).toEqual([])
    expect(suggestions('', ctx)).toEqual([])
  })
})

describe('classement', () => {
  it('trouve sans accents, par morceau de mot et par mots proches', () => {
    expect(rang('theme', 'Thème')).toBe(0)
    expect(rang('tirelire', 'Comptes (Tirelire)')).toBe(1)
    expect(rang('sbo', 'Lisbonne')).toBe(2)
    expect(rang('sourdine', 'Micro coupé', 'sourdine muet')).toBe(3)
    expect(rang('avis', 'Travis')).toBe(2)
    expect(rang('sourd xyz', 'Micro coupé', 'sourdine')).toBe(-1)
    expect(rang('  ', 'Thème')).toBe(-1)
  })
  it('met les débuts de titre devant et garde l’ordre des ex aequo', () => {
    expect(classer(['Vers Lisbonne', 'Rouen', 'Lisbonne, mai', 'Lisbonne'], 'lis', (t) => [t])).toEqual(['Lisbonne, mai', 'Lisbonne', 'Vers Lisbonne'])
  })
})

describe('ordre des groupes', () => {
  const ordre = (saisie: string, ...g: string[][]) => parForce(g, saisie, (l) => l).map((l) => l[0])
  it('met devant ce qui commence par la saisie, à la fin ce qui n’est trouvé que dans le contenu', () => {
    expect(ordre('lis', ['elise_g'], ['Idées cadeaux'], ['Vers Lisbonne'])).toEqual(['Vers Lisbonne', 'elise_g', 'Idées cadeaux'])
  })
  it('garde l’ordre prévu à force égale', () => {
    expect(ordre('sar', ['Sarah'], ['Sarl Kerjean'])).toEqual(['Sarah', 'Sarl Kerjean'])
  })
})

describe('surlignage', () => {
  it('ignore filtres, exclusions et guillemets, et garde les racines', () => {
    expect(highlightTerms('"Réunions" -demain de:alice a:image salut')).toEqual(['reunion', 'salut'])
  })
  it('marque les termes sans tenir compte des accents ni de la casse', () => {
    expect(excerpt('Une RÉUNION importante', ['reunion'])).toEqual([
      { text: 'Une ', hit: false }, { text: 'RÉUNION', hit: true }, { text: ' importante', hit: false },
    ])
  })
  it('centre un long message sur le premier terme', () => {
    const p = excerpt('x'.repeat(300) + ' cible ' + 'y'.repeat(300), ['cible'], 100)
    expect(p[0].text).toBe('…')
    expect(p.find((x) => x.hit)?.text).toBe('cible')
    expect(p.at(-1)?.text).toBe('…')
    expect(p.map((x) => x.text).join('').length).toBeLessThan(110)
  })
})

describe('dernières recherches', () => {
  beforeEach(() => localStorage.clear())
  it('garde les plus récentes sans doublon, 10 au plus, et s’efface', () => {
    for (let i = 0; i < 12; i++) rememberSearch('q' + i)
    rememberSearch('q5')
    const l = recentSearches()
    expect(l).toHaveLength(10)
    expect(l[0]).toBe('q5')
    expect(new Set(l).size).toBe(10)
    clearRecentSearches()
    expect(recentSearches()).toEqual([])
  })
})
