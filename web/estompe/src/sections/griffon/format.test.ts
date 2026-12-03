import { describe, expect, it } from 'vitest'
import { apercu, canonique, ecrire, liens, lire, raccourci, sansIds, tags, titreDe, type Bloc } from './format'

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

  it('relit à l’identique ce qu’il écrit', () => {
    expect(ecrire(lire(exemple))).toBe(exemple)
    const md = ecrire(lire(exemple))
    expect(sansIds(lire(md))).toEqual(sansIds(lire(exemple)))
  })

  it('normalise sans rien perdre : lignes vides, retours chariot, bloc de code non fermé', () => {
    const md = 'a\r\n\r\n\r\n\r\nb  \n```\nx'
    const une = ecrire(lire(md))
    expect(une).toBe('a\n\nb\n\n```\nx\n```')
    expect(ecrire(lire(une))).toBe(une)
  })

  it('point fixe sur des textes variés', () => {
    const cas = ['', '#pas un titre', '> [!note]\n> [!info] deux', '- a\nsuite', '~~~~\n```\n~~~~', '  1. x\n    - [ ] y', '***', '<b>html</b>\nencore', '> a\n\nb', '1984. une année']
    for (const md of cas) {
      const une = ecrire(lire(md))
      expect(ecrire(lire(une)), JSON.stringify(md)).toBe(une)
    }
  })

  it('remet en forme un bloc dont le texte contient d’autres blocs', () => {
    const blocs: Bloc[] = [{ id: 'a', type: 'paragraphe', texte: 'début\n# Titre\nfin' }, { id: 'b', type: 'paragraphe', texte: '   ' }]
    const c = sansIds(canonique(blocs))
    expect(c).toEqual([{ type: 'paragraphe', texte: 'début' }, { type: 'titre', niveau: 1, texte: 'Titre' }, { type: 'paragraphe', texte: 'fin' }])
    expect(canonique([{ id: 'x', type: 'titre', niveau: 2, texte: ' a ' }])[0].id).toBe('x')
  })

  it('transforme les raccourcis tapés en début de paragraphe', () => {
    const p = (texte: string): Bloc => ({ id: 'i', type: 'paragraphe', texte })
    expect(raccourci(p('## Plan'))).toMatchObject({ id: 'i', type: 'titre', niveau: 2, texte: 'Plan' })
    expect(raccourci(p('[] faire'))).toMatchObject({ type: 'tache', fait: false, texte: 'faire' })
    expect(raccourci(p('- [x] fait'))).toMatchObject({ type: 'tache', fait: true })
    expect(raccourci(p('* a'))).toMatchObject({ type: 'puce', marque: '*' })
    expect(raccourci(p('3. a'))).toMatchObject({ type: 'numero', numero: 3 })
    expect(raccourci(p('> a'))).toMatchObject({ type: 'citation' })
    expect(raccourci(p('```py'))).toMatchObject({ type: 'code', langue: 'py' })
    expect(raccourci(p('---'))).toMatchObject({ type: 'separateur' })
    expect(raccourci(p('texte'))).toBeNull()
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

describe('titre et aperçu', () => {
  it('déduit un titre du premier texte', () => {
    expect(titreDe('\n\n## **Plan** de *vol*\n\ntexte')).toBe('Plan de vol')
    expect(titreDe('```\ncode\n```')).toBe('')
  })

  it('aperçu sans syntaxe', () => {
    expect(apercu('# T\n\nVoir [[A|alias]] et **[[B]]**\n\n- [ ] tâche')).toBe('Voir alias et B tâche')
    expect(apercu('x'.repeat(200), 10)).toBe(`${'x'.repeat(9)}…`)
  })
})
