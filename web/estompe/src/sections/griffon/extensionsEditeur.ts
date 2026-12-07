import { Extension, InputRule, type Editor, type Range } from '@tiptap/core'
import type { Node as PMNode } from '@tiptap/pm/model'
import { Plugin, PluginKey } from '@tiptap/pm/state'
import { Decoration, DecorationSet } from '@tiptap/pm/view'
import Suggestion, { type SuggestionKeyDownProps, type SuggestionProps } from '@tiptap/suggestion'

const RE_TAG = /(^|[\s(,;])#([\p{L}\p{N}_\-/]+)/gu

export function tagsDe(texte: string): { debut: number; fin: number; tag: string }[] {
  const sortie: { debut: number; fin: number; tag: string }[] = []
  for (const m of texte.matchAll(RE_TAG)) {
    const mot = m[2].replace(/[/-]+$/, '')
    if (!mot || !/\p{L}/u.test(mot) || [...mot].length > 64) continue
    const debut = (m.index ?? 0) + m[1].length
    sortie.push({ debut, fin: debut + 1 + mot.length, tag: mot.toLowerCase() })
  }
  return sortie
}

function decorations(doc: PMNode): DecorationSet {
  const deco: Decoration[] = []
  doc.descendants((n, pos, parent) => {
    if (n.type.spec.code) return false
    if (!n.isText || !n.text || parent?.type.spec.code || n.marks.some((m) => m.type.spec.code || m.type.name === 'link')) return
    for (const t of tagsDe(n.text)) deco.push(Decoration.inline(pos + t.debut, pos + t.fin, { class: 'grf-tag', 'data-tag': t.tag }))
  })
  return DecorationSet.create(doc, deco)
}

export const TagsGriffon = Extension.create({
  name: 'tagsGriffon',
  addProseMirrorPlugins() {
    return [new Plugin({
      key: new PluginKey('tagsGriffon'),
      state: { init: (_, s) => decorations(s.doc), apply: (tr, ancien) => (tr.docChanged ? decorations(tr.doc) : ancien) },
      props: { decorations(state) { return this.getState(state) } },
    })]
  },
})

export const RaccourcisGriffon = Extension.create({
  name: 'raccourcisGriffon',
  addInputRules() {
    return [new InputRule({
      find: /^\[( |x|X)?\]\s$/,
      handler: ({ state, range, match, chain }) => {
        const $d = state.doc.resolve(range.from)
        if ($d.depth < 2 || $d.node(-1).type.name !== 'listItem') return null
        chain().deleteRange(range).toggleTaskList().updateAttributes('taskItem', { checked: !!match[1]?.trim() }).run()
      },
    }), new InputRule({
      find: /📅 ?(\d{4}-\d{2}-\d{2})\s$/,
      handler: ({ state, range, match }) => {
        const type = state.schema.nodes.echeance
        if (!type) return
        state.tr.replaceWith(range.from, range.to, [type.create({ date: match[1] }), state.schema.text(' ')])
      },
    }), new InputRule({
      find: /^\[\^([^\]\s^]{1,32})\]:\s$/,
      handler: ({ state, range, match, chain }) => {
        if (!state.schema.nodes.definitionNote || state.doc.resolve(range.from).parent.type.name !== 'paragraph') return null
        chain().deleteRange(range).setNode('definitionNote', { id: match[1] }).run()
      },
    }), new InputRule({
      find: /\[\^([^\]\s^]{1,32})\]$/,
      handler: ({ state, range, match }) => {
        const type = state.schema.nodes.appelNote
        if (!type || range.from === state.doc.resolve(range.from).start()) return null
        state.tr.replaceWith(range.from, range.to, type.create({ id: match[1] }))
      },
    }), new InputRule({
      find: /\[\[([^[\]\n|]+?)(?:\|([^[\]\n]+?))?\]\]$/,
      handler: ({ state, range, match }) => {
        const type = state.schema.nodes.lienNote
        if (!type) return
        state.tr.replaceWith(range.from, range.to, type.create({ cible: match[1].trim(), libelle: match[2]?.trim() || null }))
      },
    })]
  },
})

export interface Proposition { id: string; label: string; aide?: string; icone?: string }

export interface EtatMenu {
  nom: string
  items: Proposition[]
  index: number
  rect: () => DOMRect | null
  choisir: (item: Proposition) => void
}

export interface PiloteMenu {
  ouvrir: (m: EtatMenu) => void
  fermer: (nom: string) => void
  touche: (e: KeyboardEvent) => boolean
}

export interface OptionsSuggestion<T extends Proposition> {
  nom: string
  char: string
  allowSpaces?: boolean
  prefixes?: string[] | null
  items: (requete: string) => T[]
  choisir: (e: Editor, r: Range, item: T, requete: string) => void
  pilote: PiloteMenu
}

export function suggestion<T extends Proposition>(o: OptionsSuggestion<T>) {
  return Extension.create({
    name: o.nom,
    addProseMirrorPlugins() {
      const cle = new PluginKey(o.nom)
      const etat = (p: SuggestionProps<T, T>): EtatMenu => ({
        nom: o.nom,
        items: p.items,
        index: 0,
        rect: () => p.clientRect?.() ?? null,
        choisir: (item) => p.command(item as T),
      })
      return [Suggestion<T, T>({
        editor: this.editor,
        pluginKey: cle,
        char: o.char,
        allowSpaces: o.allowSpaces ?? false,
        allowedPrefixes: o.prefixes === undefined ? [' '] : o.prefixes,
        allow: ({ state, range }) => !state.doc.resolve(range.from).parent.type.spec.code,
        items: ({ query }) => o.items(query),
        command: ({ editor, range, props }) => {
          const requete = editor.state.doc.textBetween(range.from, range.to).slice(o.char.length)
          o.choisir(editor, range, props, requete)
        },
        render: () => ({
          onStart: (p) => o.pilote.ouvrir(etat(p)),
          onUpdate: (p) => o.pilote.ouvrir(etat(p)),
          onExit: () => o.pilote.fermer(o.nom),
          onKeyDown: (p: SuggestionKeyDownProps) => {
            if (p.event.key === 'Escape') { o.pilote.fermer(o.nom); return true }
            return o.pilote.touche(p.event)
          },
        }),
      })]
    },
  })
}
