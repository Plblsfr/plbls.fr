import { Extension, Mark, markInputRule, markPasteRule, mergeAttributes, Node, type AnyExtension, type JSONContent, type MarkdownToken, type NodeViewRenderer } from '@tiptap/core'
import { Link } from '@tiptap/extension-link'
import { TaskItem, TaskList } from '@tiptap/extension-list'
import { TableKit } from '@tiptap/extension-table'
import { Markdown, MarkdownManager } from '@tiptap/markdown'
import type { Node as PMNode } from '@tiptap/pm/model'
import StarterKit from '@tiptap/starter-kit'
import { ECHEANCE } from './format'

export const LIEN_NOTE = '#/griffon/lien/'
export const LIEN_TAG = '#/griffon/tag/'
export const ADRESSE_PERMISE = /^(?:https:|mailto:|#\/griffon\/)/i

const RE_LIEN_NOTE = /^\[\[([^[\]\n|]+?)(?:\|([^[\]\n]+?))?\]\]/
const RE_ECHEANCE = new RegExp(`^${ECHEANCE} ?(\\d{4}-\\d{2}-\\d{2})(?![\\d-])`)
const RE_ENTETE_CALLOUT = /^ {0,3}> ?\[!([A-Za-z][\w-]*)\]([+-]?)[ \t]*(.*)(?:\n|$)/
const RE_INCLUSION = /^!\[\[([^[\]\n]+)\]\][ \t]*(?:\n|$)/
const RE_IMAGE = /^!\[([^\]\n]*)\]\(([^)\s]+)\)[ \t]*(?:\n|$)/
const RE_APERCU = /^(https?:\/\/[^\s<>]+)[ \t]*(?:\n|$)/
const RE_SURLIGNE = /^==(?=[^\s=])((?:\\.|[^\\\n=]|=(?!=))*?[^\s\\])==(?!=)/
const RE_APPEL_NOTE = /^\[\^([^\]\s^]{1,32})\](?!:)/
const RE_DEF_NOTE = /^\[\^([^\]\s^]{1,32})\]:[ \t]*([^\n]*)(?:\n|$)/
export const MERMAID = 'mermaid'

export const titreDuLien = (cible: string) => cible.split('#')[0].trim()
export const hrefLienNote = (cible: string) => `${LIEN_NOTE}${encodeURIComponent(titreDuLien(cible))}`
export const estPdf = (src: string, alt: string) => src.startsWith('griffon:') && /\.pdf$/i.test(alt)

const debutLigne = (src: string, re: RegExp) => {
  const m = re.exec(src)
  return m ? m.index : -1
}

const chevrons = (texte: string) => texte.split('\n').map((l) => (l ? `> ${l}` : '>')).join('\n')

export const LienNote = Node.create({
  name: 'lienNote',
  group: 'inline',
  inline: true,
  atom: true,
  selectable: true,
  addAttributes() {
    return { cible: { default: '' }, libelle: { default: null } }
  },
  parseHTML() {
    return [{ tag: 'a[data-lien-note]', getAttrs: (el) => ({ cible: (el as HTMLElement).dataset.lienNote ?? '', libelle: (el as HTMLElement).dataset.libelle || null }) }]
  },
  renderHTML({ node }) {
    const { cible, libelle } = node.attrs as { cible: string; libelle: string | null }
    return ['a', { class: 'grf-lien', href: hrefLienNote(cible), 'data-lien-note': cible, ...(libelle ? { 'data-libelle': libelle } : {}) }, libelle || cible]
  },
  renderText({ node }) {
    return node.attrs.libelle || node.attrs.cible
  },
  markdownTokenizer: {
    name: 'lienNote',
    level: 'inline',
    start: (src: string) => src.indexOf('[['),
    tokenize(src: string) {
      const m = RE_LIEN_NOTE.exec(src)
      if (!m || !titreDuLien(m[1])) return undefined
      return { type: 'lienNote', raw: m[0], cible: m[1].trim(), libelle: m[2]?.trim() || null }
    },
  },
  parseMarkdown(token: MarkdownToken, h) {
    return h.createNode('lienNote', { cible: token.cible, libelle: token.libelle })
  },
  renderMarkdown(node: JSONContent) {
    const { cible, libelle } = (node.attrs ?? {}) as { cible: string; libelle: string | null }
    return `[[${cible}${libelle ? `|${libelle}` : ''}]]`
  },
})

export const Echeance = Node.create({
  name: 'echeance',
  group: 'inline',
  inline: true,
  atom: true,
  selectable: true,
  addAttributes() {
    return { date: { default: '' } }
  },
  parseHTML() {
    return [{ tag: 'span[data-echeance]', getAttrs: (el) => ({ date: (el as HTMLElement).dataset.echeance ?? '' }) }]
  },
  renderHTML({ node }) {
    return ['span', { class: 'grf-echeance-puce', 'data-echeance': node.attrs.date }, `${ECHEANCE} ${node.attrs.date}`]
  },
  renderText({ node }) {
    return `${ECHEANCE} ${node.attrs.date}`
  },
  markdownTokenizer: {
    name: 'echeance',
    level: 'inline',
    start: (src: string) => src.indexOf(ECHEANCE),
    tokenize(src: string) {
      const m = RE_ECHEANCE.exec(src)
      return m ? { type: 'echeance', raw: m[0], date: m[1] } : undefined
    },
  },
  parseMarkdown(token: MarkdownToken, h) {
    return h.createNode('echeance', { date: token.date })
  },
  renderMarkdown(node: JSONContent) {
    return `${ECHEANCE} ${node.attrs?.date ?? ''}`
  },
})

export const Callout = Node.create({
  name: 'callout',
  group: 'block',
  content: 'block+',
  defining: true,
  addAttributes() {
    return { genre: { default: 'note' }, titre: { default: '' }, repli: { default: '' } }
  },
  parseHTML() {
    return [{ tag: 'aside[data-callout]', getAttrs: (el) => ({ genre: (el as HTMLElement).dataset.callout ?? 'note', titre: (el as HTMLElement).dataset.titre ?? '', repli: (el as HTMLElement).dataset.repli ?? '' }) }]
  },
  renderHTML({ node, HTMLAttributes }) {
    return ['aside', mergeAttributes(HTMLAttributes, { class: 'grf-callout', 'data-callout': node.attrs.genre, 'data-genre': node.attrs.genre, 'data-titre': node.attrs.titre, 'data-repli': node.attrs.repli }), 0]
  },
  markdownTokenizer: {
    name: 'callout',
    level: 'block',
    start: (src: string) => debutLigne(src, /^ {0,3}> ?\[!/m),
    tokenize(src: string, _tokens, lexer) {
      const m = RE_ENTETE_CALLOUT.exec(src)
      if (!m) return undefined
      let raw = m[0]
      const corps: string[] = []
      let reste = src.slice(raw.length)
      for (;;) {
        const l = /^ {0,3}>(.*)(?:\n|$)/.exec(reste)
        if (!l?.[0] || RE_ENTETE_CALLOUT.test(reste)) break
        corps.push(l[1].replace(/^ /, ''))
        raw += l[0]
        reste = reste.slice(l[0].length)
      }
      return { type: 'callout', raw, genre: m[1].toLowerCase(), repli: m[2], titre: m[3].trim(), tokens: lexer.blockTokens(corps.join('\n')) }
    },
  },
  parseMarkdown(token: MarkdownToken, h) {
    const contenu = h.parseChildren(token.tokens ?? [])
    return h.createNode('callout', { genre: token.genre, titre: token.titre, repli: token.repli }, contenu.length ? contenu : [h.createNode('paragraph')])
  },
  renderMarkdown(node: JSONContent, h) {
    const { genre, titre, repli } = (node.attrs ?? {}) as { genre: string; titre: string; repli: string }
    const entete = `> [!${genre}]${repli}${titre ? ` ${titre}` : ''}`
    const corps = h.renderChildren(node.content ?? [], '\n\n').replace(/\n+$/, '')
    return corps.trim() ? `${entete}\n${chevrons(corps)}` : entete
  },
})

export const Inclusion = Node.create({
  name: 'inclusion',
  group: 'block',
  atom: true,
  selectable: true,
  draggable: true,
  addAttributes() {
    return { cible: { default: '' } }
  },
  parseHTML() {
    return [{ tag: 'div[data-inclusion]', getAttrs: (el) => ({ cible: (el as HTMLElement).dataset.inclusion ?? '' }) }]
  },
  renderHTML({ node }) {
    return ['div', { class: 'grf-inclusion', 'data-inclusion': node.attrs.cible }, node.attrs.cible]
  },
  markdownTokenizer: {
    name: 'inclusion',
    level: 'block',
    start: (src: string) => debutLigne(src, /^!\[\[/m),
    tokenize(src: string) {
      const m = RE_INCLUSION.exec(src)
      return m ? { type: 'inclusion', raw: m[0], cible: m[1].trim() } : undefined
    },
  },
  parseMarkdown(token: MarkdownToken, h) {
    return h.createNode('inclusion', { cible: token.cible })
  },
  renderMarkdown(node: JSONContent) {
    return `![[${node.attrs?.cible ?? ''}]]`
  },
})

export const ApercuLien = Node.create({
  name: 'apercuLien',
  group: 'block',
  atom: true,
  selectable: true,
  draggable: true,
  addAttributes() {
    return { url: { default: '' } }
  },
  parseHTML() {
    return [{ tag: 'div[data-apercu]', getAttrs: (el) => ({ url: (el as HTMLElement).dataset.apercu ?? '' }) }]
  },
  renderHTML({ node }) {
    return ['div', { class: 'grf-carte', 'data-apercu': node.attrs.url }, node.attrs.url]
  },
  markdownTokenizer: {
    name: 'apercuLien',
    level: 'block',
    start: (src: string) => debutLigne(src, /^https?:\/\//m),
    tokenize(src: string) {
      const m = RE_APERCU.exec(src)
      return m ? { type: 'apercuLien', raw: m[0], url: m[1] } : undefined
    },
  },
  parseMarkdown(token: MarkdownToken, h) {
    return h.createNode('apercuLien', { url: token.url })
  },
  renderMarkdown(node: JSONContent) {
    return String(node.attrs?.url ?? '')
  },
})

export const ImageBloc = Node.create({
  name: 'imageGriffon',
  group: 'block',
  atom: true,
  selectable: true,
  draggable: true,
  addAttributes() {
    return { src: { default: '' }, alt: { default: '' } }
  },
  parseHTML() {
    return [{ tag: 'figure[data-image]', getAttrs: (el) => ({ src: (el as HTMLElement).dataset.image ?? '', alt: (el as HTMLElement).dataset.alt ?? '' }) }]
  },
  renderHTML({ node }) {
    return ['figure', { class: 'grf-figure', 'data-image': node.attrs.src, 'data-alt': node.attrs.alt }, node.attrs.alt]
  },
  markdownTokenizer: {
    name: 'imageBloc',
    level: 'block',
    start: (src: string) => debutLigne(src, /^!\[(?!\[)/m),
    tokenize(src: string) {
      const m = RE_IMAGE.exec(src)
      return m ? { type: 'imageBloc', raw: m[0], alt: m[1], src: m[2] } : undefined
    },
  },
  markdownTokenName: 'imageBloc',
  parseMarkdown(token: MarkdownToken, h) {
    return h.createNode('imageGriffon', { src: token.src, alt: token.alt })
  },
  renderMarkdown(node: JSONContent) {
    return `![${node.attrs?.alt ?? ''}](${node.attrs?.src ?? ''})`
  },
})

export const Surligne = Mark.create({
  name: 'surligne',
  parseHTML() {
    return [{ tag: 'mark' }]
  },
  renderHTML({ HTMLAttributes }) {
    return ['mark', mergeAttributes(HTMLAttributes, { class: 'grf-surligne' }), 0]
  },
  addKeyboardShortcuts() {
    return { 'Mod-Shift-h': () => this.editor.commands.toggleMark(this.name) }
  },
  addInputRules() {
    return [markInputRule({ find: /(?:^|\s)(==(?!\s)([^=]+?)(?<!\s)==)$/, type: this.type })]
  },
  addPasteRules() {
    return [markPasteRule({ find: /(?:^|\s)(==(?!\s)([^=]+?)(?<!\s)==)/g, type: this.type })]
  },
  markdownTokenizer: {
    name: 'surligne',
    level: 'inline',
    start: (src: string) => src.indexOf('=='),
    tokenize(src: string, _tokens, lexer) {
      const m = RE_SURLIGNE.exec(src)
      return m ? { type: 'surligne', raw: m[0], tokens: lexer.inlineTokens(m[1]) } : undefined
    },
  },
  parseMarkdown(token: MarkdownToken, h) {
    return h.applyMark('surligne', h.parseInline(token.tokens ?? []))
  },
  renderMarkdown(node: JSONContent, h) {
    return `==${h.renderChildren(node)}==`
  },
})

export const AppelNote = Node.create({
  name: 'appelNote',
  group: 'inline',
  inline: true,
  atom: true,
  selectable: true,
  addAttributes() {
    return { id: { default: '1' } }
  },
  parseHTML() {
    return [{ tag: 'sup[data-appel-note]', getAttrs: (el) => ({ id: (el as HTMLElement).dataset.appelNote ?? '1' }) }]
  },
  renderHTML({ node }) {
    return ['sup', { class: 'grf-appel-note', 'data-appel-note': node.attrs.id }, String(node.attrs.id)]
  },
  renderText({ node }) {
    return `[^${node.attrs.id}]`
  },
  markdownTokenizer: {
    name: 'appelNote',
    level: 'inline',
    start: (src: string) => src.indexOf('[^'),
    tokenize(src: string) {
      const m = RE_APPEL_NOTE.exec(src)
      return m ? { type: 'appelNote', raw: m[0], id: m[1] } : undefined
    },
  },
  parseMarkdown(token: MarkdownToken, h) {
    return h.createNode('appelNote', { id: token.id })
  },
  renderMarkdown(node: JSONContent) {
    return `[^${node.attrs?.id ?? '1'}]`
  },
})

export const DefinitionNote = Node.create({
  name: 'definitionNote',
  group: 'block',
  content: 'inline*',
  defining: true,
  addAttributes() {
    return { id: { default: '1' } }
  },
  parseHTML() {
    return [{ tag: 'div[data-definition-note]', getAttrs: (el) => ({ id: (el as HTMLElement).dataset.definitionNote ?? '1' }) }]
  },
  renderHTML({ node }) {
    return ['div', { class: 'grf-def-note', 'data-definition-note': node.attrs.id, 'data-id': node.attrs.id }, 0]
  },
  markdownTokenizer: {
    name: 'definitionNote',
    level: 'block',
    start: (src: string) => debutLigne(src, /^\[\^[^\]\s^]+\]:/m),
    tokenize(src: string, _tokens, lexer) {
      const m = RE_DEF_NOTE.exec(src)
      return m ? { type: 'definitionNote', raw: m[0], id: m[1], tokens: lexer.inlineTokens(m[2].trim()) } : undefined
    },
  },
  parseMarkdown(token: MarkdownToken, h) {
    return h.createNode('definitionNote', { id: token.id }, h.parseInline(token.tokens ?? []))
  },
  renderMarkdown(node: JSONContent, h) {
    return `[^${node.attrs?.id ?? '1'}]: ${h.renderChildren(node.content ?? [])}`.trimEnd()
  },
})

export function prochainIdNote(doc: PMNode): string {
  let max = 0
  doc.descendants((n) => {
    if (n.type.name === 'appelNote' || n.type.name === 'definitionNote') {
      const v = Number(n.attrs.id)
      if (Number.isInteger(v) && v > max) max = v
    }
  })
  return String(max + 1)
}

export const Brut = Node.create({
  name: 'brut',
  group: 'block',
  content: 'text*',
  marks: '',
  code: true,
  defining: true,
  addAttributes() {
    return {}
  },
  parseHTML() {
    return [{ tag: 'pre[data-brut]', preserveWhitespace: 'full' }]
  },
  renderHTML() {
    return ['pre', { class: 'grf-brut', 'data-brut': '' }, ['code', 0]]
  },
  markdownTokenName: 'html',
  parseMarkdown(token: MarkdownToken, h) {
    const raw = String(token.raw ?? token.text ?? '')
    if (!token.block) return h.createTextNode(raw)
    const texte = raw.replace(/\n+$/, '')
    return h.createNode('brut', {}, texte ? [h.createTextNode(texte)] : [])
  },
  renderMarkdown(node: JSONContent) {
    return (node.content ?? []).map((c) => c.text ?? '').join('')
  },
})

export const ImageEnLigne = Extension.create({
  name: 'imageEnLigne',
  markdownTokenName: 'image',
  parseMarkdown(token: MarkdownToken, h) {
    return h.createTextNode(String(token.raw ?? ''))
  },
})

const ATOMES_DE_RACINE = new Set(['apercuLien', 'inclusion'])
const PARENTS_D_ATOMES = new Set(['doc', 'callout'])

function enParagraphe(n: JSONContent): JSONContent {
  if (n.type === 'inclusion') return { type: 'paragraph', content: [{ type: 'text', text: '!' }, { type: 'lienNote', attrs: { cible: n.attrs?.cible ?? '', libelle: null } }] }
  const url = String(n.attrs?.url ?? '')
  return { type: 'paragraph', content: url ? [{ type: 'text', text: url, marks: [{ type: 'link', attrs: { href: url } }] }] : [] }
}

const paragrapheVide = (n?: JSONContent) => n?.type === 'paragraph' && !n.content?.length

export function normaliser(n: JSONContent): JSONContent {
  if (!n.content) return n
  let content = n.content.map((c) => {
    const enfant = normaliser(c)
    return ATOMES_DE_RACINE.has(enfant.type ?? '') && !PARENTS_D_ATOMES.has(n.type ?? '') ? enParagraphe(enfant) : enfant
  })
  if ((n.type === 'listItem' || n.type === 'taskItem') && paragrapheVide(content[0]) && content[1]?.type === 'paragraph') content = content.slice(1)
  if (n.type === 'doc') {
    const pleins = content.filter((c) => !paragrapheVide(c))
    content = pleins.length ? pleins : [{ type: 'paragraph' }]
  }
  return { ...n, content }
}

export function echapperTexte(texte: string): string {
  return texte
    .replace(/&(?=#?\w+;)/g, '&amp;')
    .replace(/<(?=[A-Za-z/!?])/g, '&lt;')
    .replace(/(^|\n)>/g, '$1&gt;')
    .replace(/[\\`*~[\]]/g, '\\$&')
    .replace(/=(?==)|(?<==)=/g, '\\=')
    .replace(/(?<![\p{L}\p{N}])_|_(?![\p{L}\p{N}])/gu, '\\_')
}

type Interne = { codeTypes: Set<string>; encodeTextForMarkdown: (texte: string, node: JSONContent, parent?: JSONContent) => string }
const prototype = MarkdownManager.prototype as unknown as Interne
prototype.encodeTextForMarkdown = function (this: Interne, texte, node, parent) {
  const code = (parent?.type && this.codeTypes.has(parent.type)) || (node.marks ?? []).some((m) => this.codeTypes.has(typeof m === 'string' ? m : m.type))
  return code ? texte : echapperTexte(texte)
}

const Tache = TaskItem.extend({
  addNodeView() {
    const vueDeBase = this.parent!()
    return (p) => {
      const vue = vueDeBase!(p)
      const zone = (vue.dom as HTMLElement).querySelector('label')!
      zone.addEventListener('change', (e) => {
        if (!p.editor.isEditable) return
        e.stopPropagation()
        const pos = p.getPos()
        const node = pos === undefined ? null : p.view.state.doc.nodeAt(pos)
        if (node) p.view.dispatch(p.view.state.tr.setNodeMarkup(pos!, undefined, { ...node.attrs, checked: (e.target as HTMLInputElement).checked }))
      }, true)
      return vue
    }
  },
})

export type Vues = Partial<Record<'lienNote' | 'echeance' | 'callout' | 'inclusion' | 'apercuLien' | 'imageGriffon' | 'appelNote', NodeViewRenderer>>

const avecVue = <T extends Node>(n: T, vue?: NodeViewRenderer) => (vue ? n.extend({ addNodeView: () => vue }) : n)

export function extensionsGriffon(vues: Vues = {}, autres: AnyExtension[] = []): AnyExtension[] {
  return [
    StarterKit.configure({
      heading: { levels: [1, 2, 3, 4, 5, 6] },
      link: false,
      underline: false,
      codeBlock: { defaultLanguage: null },
    }),
    Link.configure({
      openOnClick: false,
      autolink: true,
      linkOnPaste: true,
      defaultProtocol: 'https',
      protocols: ['https', 'mailto'],
      isAllowedUri: (url) => ADRESSE_PERMISE.test(url),
      HTMLAttributes: { target: '_blank', rel: 'noopener noreferrer nofollow' },
    }),
    TaskList,
    Tache.configure({ nested: true, onReadOnlyChecked: () => false, a11y: { checkboxLabel: (n) => `Cocher ${n.firstChild?.textContent.trim() || 'cette ligne'}` } }),
    TableKit.configure({ table: { resizable: false } }),
    avecVue(LienNote, vues.lienNote),
    avecVue(Echeance, vues.echeance),
    avecVue(Callout, vues.callout),
    avecVue(Inclusion, vues.inclusion),
    avecVue(ApercuLien, vues.apercuLien),
    avecVue(ImageBloc, vues.imageGriffon),
    avecVue(AppelNote, vues.appelNote),
    DefinitionNote,
    Surligne,
    ImageEnLigne,
    Brut,
    Markdown.configure({ indentation: { style: 'space', size: 2 } }),
    ...autres,
  ]
}

let gestionnaire: MarkdownManager | null = null
const manager = () => (gestionnaire ??= new MarkdownManager({ extensions: extensionsGriffon(), indentation: { style: 'space', size: 2 } }))

const desechapper = (t: string) => t.replace(/\\([\\`*_~[\]!=])/g, '$1')

function horsCode(md: string, f: (ligne: string) => string): string {
  let cloture: string | null = null
  return md.split('\n').map((l) => {
    const m = /^\s*(`{3,}|~{3,})/.exec(l)
    if (cloture) { if (m && m[1][0] === cloture[0] && m[1].length >= cloture.length) cloture = null; return l }
    if (m) { cloture = m[1]; return l }
    return f(l)
  }).join('\n')
}

export const nettoyer = (md: string) =>
  horsCode(md, (l) => l
    .replace(/\[([^\]\n]+)\]\((https?:\/\/[^)\s]+)\)/g, (tout, texte: string, href: string) => (desechapper(texte) === href ? href : tout))
    .replace(/\\!\[\[/g, '![[')
    .replace(/^(?:&nbsp;|\u00a0)$/, '')
    .replace(/(?<=\S) $/, ''))
    .replace(/\n{3,}/g, '\n\n').replace(/^\n+/, '').replace(/\s+$/, '')
export const versDoc = (md: string, m: MarkdownManager = manager()): JSONContent => normaliser(m.parse(md.replace(/\r\n?/g, '\n')))
export const versMarkdown = (doc: JSONContent, m: MarkdownManager = manager()): string => nettoyer(m.serialize(doc))
