import { describe, expect, it } from 'vitest'
import { apercu, epurer, liens, lire, tags, type Bloc, type ContenuBloc } from './format'

const sansIds = (blocs: Bloc[]): ContenuBloc[] => blocs.map(({ id: _, ...b }) => b as ContenuBloc)

const exemple = `# Courses de la semaine

Penser au **marché** samedi, voir [[Recettes|les recettes]] #maison
et la liste d'hier.

- pain
- lait
  - demi-écrémé
1. primeur
2) boucherie
- [ ] Appeler le plombier 📅 2026-12-05
- [x] Payer la cantine

> [!attention]- Allergies
> Pas d'arachides.
>
> Ni de sésame.

> Une citation
> sur deux lignes

\`\`\`ts
const a = '# pas un titre'

\`\`\`

---

![Plan](griffon:file/0b8f2a52-6f4e-4a3c-9a1e-2f5c0d7e8a91)

![[Recettes]]

https://exemple.fr/page?a=1

| a | b |
|---|---|
| 1 | 2 |`

describe('format markdown étendu', () => {
  it('découpe chaque construction en son bloc', () => {
    const b = sansIds(lire(exemple))
    expect(b.map((x) => x.type)).toEqual([
      'titre', 'paragraphe', 'puce', 'puce', 'puce', 'numero', 'numero', 'tache', 'tache', 'callout', 'citation', 'code', 'separateur', 'image', 'inclusion', 'lien', 'brut',
    ])
    expect(b[1]).toEqual({ type: 'paragraphe', texte: "Penser au **marché** samedi, voir [[Recettes|les recettes]] #maison\net la liste d'hier." })
    expect(b[4]).toEqual({ type: 'puce', niveau: 1, marque: '-', texte: 'demi-écrémé' })
    expect(b[6]).toEqual({ type: 'numero', niveau: 0, numero: 2, delim: ')', texte: 'boucherie' })
    expect(b[7]).toEqual({ type: 'tache', niveau: 0, fait: false, echeance: '2026-12-05', texte: 'Appeler le plombier' })
    expect(b[9]).toEqual({ type: 'callout', genre: 'attention', repli: '-', titre: 'Allergies', texte: "Pas d'arachides.\n\nNi de sésame." })
    expect(b[11]).toEqual({ type: 'code', cloture: '```', langue: 'ts', texte: "const a = '# pas un titre'\n" })
  })

})

describe('tags et liens (mêmes règles que le serveur)', () => {
  it('tags hors code et titres', () => {
    const md = '# Titre\n\nUne idée #Projet et #projet/griffon, #2024 non.\n`#pas` ni ```#non```\n```\n#bloc\n```\nmot#colle (#parenthese) #fin-'
    expect(tags(md)).toEqual(['fin', 'parenthese', 'projet', 'projet/griffon'])
    expect(tags('~~~\n#a\n~~~\n#b')).toEqual(['b'])
    expect(tags('#a\n```\n#b')).toEqual(['a'])
    expect(tags('#été #Ça')).toEqual(['ça', 'été'])
  })

  it('liens avec alias, ancre et inclusion', () => {
    expect(liens('Voir [[Courses]], [[Recette|la recette]], ![[Plan#Étape 2]] et [[ ]].\n`[[code]]` [[a [[b]]')).toEqual(['b', 'courses', 'plan', 'recette'])
  })
})

describe('aperçu', () => {
  it('aperçu sans syntaxe', () => {
    expect(apercu('# T\n\nVoir [[A|alias]] et **[[B]]**\n\n- [ ] tâche')).toBe('Voir alias et B tâche')
    expect(apercu('Un ==mot== cité[^1].\n\n[^1]: La source.')).toBe('Un mot cité. La source.')
    expect(apercu('x'.repeat(200), 10)).toBe(`${'x'.repeat(9)}…`)
    expect(apercu('| Poste | Prix |\n| --- | ---: |\n| Meubles | 3 |')).toBe('Poste · Prix Meubles · 3')
    expect(apercu('## Ingrédients')).toBe('Ingrédients')
    expect(epurer('Voici\n```mermaid\nflowchart LR\n  A --> B\n```')).toBe('Voici\nSchéma')
    expect(apercu('![](griffon:file/x)')).toBe('Photo')
    expect(apercu('```mermaid\nflowchart LR\n```')).toBe('Schéma')
    expect(epurer('Courses\n- [ ] Beurre **salé** et [[Liste|la liste]]')).toBe('Courses\nBeurre salé et la liste')
  })
})
