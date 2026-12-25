import type { Editor, Range } from '@tiptap/core'
import type { IconName } from '@plbls/ui-svelte'
import { MERMAID, prochainIdNote } from './schema'

export interface Commande {
  id: string
  label: string
  aide: string
  icone: IconName
  motsCles: string
  executer: (e: Editor, r: Range) => void
}

export interface ActionsExternes {
  joindre: () => void
}

const aujourdhui = () => new Date().toISOString().slice(0, 10)

const EXEMPLE_MERMAID = 'flowchart LR\n  A[Idée] --> B[Note]\n  B --> C[Action]'

export function insererNoteBasPage(e: Editor, r: Range) {
  const id = prochainIdNote(e.state.doc)
  e.chain().focus().deleteRange(r).insertContent({ type: 'appelNote', attrs: { id } }).run()
  const fin = e.state.doc.content.size
  e.chain().insertContentAt(fin, { type: 'definitionNote', attrs: { id } }).run()
  e.chain().focus(fin + 1).scrollIntoView().run()
}

export function commandes(x: ActionsExternes): Commande[] {
  const base = (e: Editor, r: Range) => e.chain().focus().deleteRange(r)
  return [
    { id: 'texte', label: 'Texte', aide: 'Paragraphe simple', icone: 'list', motsCles: 'paragraphe texte', executer: (e, r) => base(e, r).setParagraph().run() },
    { id: 'h1', label: 'Titre 1', aide: 'Grand titre de section', icone: 'titre', motsCles: 'titre heading h1 #', executer: (e, r) => base(e, r).setHeading({ level: 1 }).run() },
    { id: 'h2', label: 'Titre 2', aide: 'Titre moyen', icone: 'titre', motsCles: 'titre heading h2 ##', executer: (e, r) => base(e, r).setHeading({ level: 2 }).run() },
    { id: 'h3', label: 'Titre 3', aide: 'Petit titre', icone: 'titre', motsCles: 'titre heading h3 ###', executer: (e, r) => base(e, r).setHeading({ level: 3 }).run() },
    { id: 'puces', label: 'Liste à puces', aide: 'Liste simple', icone: 'list', motsCles: 'liste puces bullet ul -', executer: (e, r) => base(e, r).toggleBulletList().run() },
    { id: 'numeros', label: 'Liste numérotée', aide: 'Liste ordonnée', icone: 'numerote', motsCles: 'liste numerotee ordonnee ol 1.', executer: (e, r) => base(e, r).toggleOrderedList().run() },
    { id: 'taches', label: 'Tâches', aide: 'Liste de cases à cocher', icone: 'tache', motsCles: 'tache todo case cocher checklist []', executer: (e, r) => base(e, r).toggleTaskList().run() },
    { id: 'echeance', label: 'Échéance', aide: 'Date limite dans la ligne', icone: 'calendar', motsCles: 'echeance date limite rappel', executer: (e, r) => base(e, r).insertContent([{ type: 'echeance', attrs: { date: aujourdhui() } }, { type: 'text', text: ' ' }]).run() },
    { id: 'citation', label: 'Citation', aide: 'Texte cité', icone: 'citation', motsCles: 'citation quote >', executer: (e, r) => base(e, r).toggleBlockquote().run() },
    { id: 'encadre', label: 'Encadré', aide: 'Note, astuce, attention…', icone: 'encadre', motsCles: 'encadre callout note info astuce attention danger important', executer: (e, r) => base(e, r).wrapIn('callout', { genre: 'note', titre: '', repli: '' }).run() },
    { id: 'code', label: 'Code', aide: 'Bloc de code', icone: 'codeligne', motsCles: 'code bloc programme ```', executer: (e, r) => base(e, r).toggleCodeBlock().run() },
    { id: 'diagramme', label: 'Diagramme', aide: 'Schéma à partir d’un texte', icone: 'diagramme', motsCles: 'diagramme schema mermaid graphe flowchart organigramme sequence', executer: (e, r) => base(e, r).insertContent({ type: 'codeBlock', attrs: { language: MERMAID }, content: [{ type: 'text', text: EXEMPLE_MERMAID }] }).run() },
    { id: 'note-bas', label: 'Note de bas de page', aide: 'Une note en bas de page', icone: 'notebas', motsCles: 'note bas page renvoi footnote reference source', executer: insererNoteBasPage },
    { id: 'tableau', label: 'Tableau', aide: 'Trois colonnes, trois lignes', icone: 'tableau', motsCles: 'tableau table grille', executer: (e, r) => base(e, r).insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run() },
    { id: 'separateur', label: 'Séparateur', aide: 'Trait horizontal', icone: 'separateur', motsCles: 'separateur trait ligne hr ---', executer: (e, r) => base(e, r).setHorizontalRule().run() },
    { id: 'lien-note', label: 'Lien vers une note', aide: 'Vers une autre de tes notes', icone: 'griffon', motsCles: 'lien note page wiki [[', executer: (e, r) => base(e, r).insertContent('[[').run() },
    { id: 'inclusion', label: 'Inclure une note', aide: 'Affiche une autre note ici', icone: 'file', motsCles: 'inclure inclusion integrer note embed', executer: (e, r) => base(e, r).insertContent({ type: 'inclusion', attrs: { cible: '' } }).run() },
    { id: 'apercu', label: 'Lien web avec aperçu', aide: 'Carte d’un site', icone: 'lien', motsCles: 'lien web apercu url signet bookmark', executer: (e, r) => base(e, r).insertContent({ type: 'apercuLien', attrs: { url: '' } }).run() },
    { id: 'fichier', label: 'Image ou PDF', aide: 'Joindre un fichier', icone: 'image', motsCles: 'image photo pdf fichier joindre', executer: (e, r) => { base(e, r).run(); x.joindre() } },
  ]
}

const simplifier = (t: string) => t.toLowerCase().normalize('NFD').replace(/\p{Diacritic}/gu, '')

export function filtrer<T extends { label: string; motsCles?: string }>(liste: T[], requete: string): T[] {
  const q = simplifier(requete.trim())
  if (!q) return liste
  return liste
    .map((c) => ({ c, l: simplifier(c.label).indexOf(q), m: simplifier(`${c.label} ${c.motsCles ?? ''}`).indexOf(q) }))
    .filter((x) => x.m >= 0)
    .sort((a, b) => (a.l < 0 ? 1e3 : a.l) - (b.l < 0 ? 1e3 : b.l))
    .map((x) => x.c)
}
