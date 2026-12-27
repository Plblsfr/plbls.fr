<script lang="ts">
  import { Icon, type IconName, menuFrom, type MenuItem } from '@plbls/ui-svelte'
  import { onDestroy, onMount, tick } from 'svelte'
  import { Editor } from '@tiptap/core'
  import { BubbleMenu } from '@tiptap/extension-bubble-menu'
  import { FileHandler } from '@tiptap/extension-file-handler'
  import { Placeholder } from '@tiptap/extensions'
  import { NodeSelection, TextSelection, type Transaction } from '@tiptap/pm/state'
  import { computePosition, flip, offset, shift } from '@floating-ui/dom'
  import BoutonDictee from '../../components/BoutonDictee.svelte'
  import type { Dictee } from '../../lib/dictee.svelte'
  import Lightbox from '../../components/Lightbox.svelte'
  import { platform } from '../../lib/platform'
  import { router } from '../../lib/route.svelte'
  import { telecharger } from '../../lib/telechargements.svelte'
  import { notify } from '../../lib/ui'
  import { TYPES_FICHIER } from './api'
  import { commandes, filtrer, type Commande } from './commandes'
  import type { RefusFichier } from './depot'
  import { diagrammes } from './diagrammes'
  import { RaccourcisGriffon, suggestion, TagsGriffon, type EtatMenu, type PiloteMenu, type Proposition } from './extensionsEditeur'
  import { extensionsGriffon, LIEN_TAG, versDoc, versMarkdown } from './schema'
  import { Abonnes, vues, type Apercu, type Inclusion } from './vuesNoeuds'

  let {
    contenu,
    lectureSeule = false,
    onchange,
    existe,
    image,
    fichier,
    inclusion,
    joindre,
    refusFichiers = {},
    reessayerFichier = () => {},
    retirerFichier = () => {},
    apercu,
    dictee,
    titres: tousLesTitres = [],
    tags = [],
  }: {
    contenu: string
    lectureSeule?: boolean
    onchange: (md: string) => void
    existe: (titre: string) => boolean
    image: (src: string) => Promise<string | null>
    fichier: (src: string) => Promise<Blob | null>
    inclusion: (titre: string) => Inclusion | null
    joindre: (f: File) => Promise<string | null>
    refusFichiers?: Record<string, RefusFichier>
    reessayerFichier?: (src: string) => void
    retirerFichier?: (src: string) => void
    apercu: (url: string) => Promise<Apercu | null>
    dictee?: Dictee
    titres?: string[]
    tags?: string[]
  } = $props()

  const titres = $derived([...new Set(tousLesTitres)])
  const liste = `titres-${Math.random().toString(36).slice(2)}`
  const tactile = typeof matchMedia === 'function' && matchMedia('(pointer: coarse)').matches
  const abonnes = new Abonnes()

  let hote = $state<HTMLDivElement>()
  let cadre = $state<HTMLDivElement>()
  let bulle = $state<HTMLDivElement>()
  let barre = $state<HTMLDivElement>()
  let popup = $state<HTMLDivElement>()
  let choixFichier = $state<HTMLInputElement>()
  let editor = $state<Editor | null>(null)
  let dernier = ''
  let version = $state(0)
  let focus = $state(false)
  let menu = $state<EtatMenu | null>(null)
  let poignee = $state<{ pos: number; haut: number; gauche: number } | null>(null)
  let lien = $state<{ href: string } | null>(null)
  let clavier = $state(0)
  let agrandie = $state<{ src: string; url: string; nom: string } | null>(null)

  function ouvrir(href: string) {
    if (!href) return
    if (href.startsWith('#/')) { router.go(href); return }
    const a = document.createElement('a')
    a.href = href
    a.target = '_blank'
    a.rel = 'noopener noreferrer nofollow'
    a.click()
  }

  const INDISPONIBLE = 'Ce fichier n’a pas pu être lu. Vérifie ta connexion, puis réessaie.'

  async function telechargerFichier(src: string, nom: string) {
    const blob = await fichier(src)
    if (blob) await telecharger({ blob, nom })
    else notify.fail(INDISPONIBLE)
  }

  async function ouvrirPdf(src: string, nom: string) {
    if (!(await platform.ouvrirFichier?.(() => image(src)))) await telechargerFichier(src, nom)
  }

  const nomImage = (nom: string, type: string) => (/\.\w{3,4}$/.test(nom) ? nom : `${nom || 'image'}.${type.split('/')[1]?.replace('jpeg', 'jpg') || 'png'}`)

  async function telechargerImage(src: string, nom: string) {
    const blob = await fichier(src)
    if (blob) await telecharger({ blob, nom: nomImage(nom, blob.type) })
    else notify.fail(INDISPONIBLE)
  }

  const pilote: PiloteMenu = {
    ouvrir: (m) => { menu = { ...m, index: menu?.nom === m.nom ? Math.min(menu.index, Math.max(0, m.items.length - 1)) : 0 } },
    fermer: (nom) => { if (menu?.nom === nom) menu = null },
    touche: (e) => {
      if (!menu || !menu.items.length) return false
      const n = menu.items.length
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { menu.index = (menu.index + (e.key === 'ArrowDown' ? 1 : n - 1)) % n; return true }
      if (e.key === 'Enter' || e.key === 'Tab') { menu.choisir(menu.items[menu.index]); return true }
      return false
    },
  }

  $effect(() => {
    const m = menu
    const p = popup
    if (!m || !p || !m.items.length) return
    const r = m.rect()
    if (!r) return
    void computePosition({ getBoundingClientRect: () => m.rect() ?? r }, p, { strategy: 'fixed', placement: 'bottom-start', middleware: [offset(6), flip({ padding: 8 }), shift({ padding: 8 })] }).then(({ x, y }) => {
      p.style.left = `${x}px`
      p.style.top = `${y}px`
    })
    p.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' })
  })

  const liste_commandes = commandes({ joindre: () => choixFichier?.click() })
  type Prop = Proposition & { commande?: Commande; cible?: string; tag?: string }

  const slash = suggestion<Prop>({
    nom: 'commandes',
    char: '/',
    items: (q) => filtrer(liste_commandes, q).map((c) => ({ id: c.id, label: c.label, aide: c.aide, icone: c.icone, commande: c })),
    choisir: (e, r, item) => item.commande?.executer(e, r),
    pilote,
  })

  const crochets = suggestion<Prop>({
    nom: 'lienNote',
    char: '[[',
    allowSpaces: true,
    prefixes: null,
    items: (q) => {
      const t = q.replace(/\]+$/, '').trim()
      const trouves = filtrer(titres.map((x) => ({ label: x })), t).slice(0, 8).map((x) => ({ id: `n:${x.label}`, label: x.label, icone: 'file', cible: x.label }))
      const exact = trouves.some((x) => x.label.toLowerCase() === t.toLowerCase())
      return t && !exact ? [...trouves, { id: 'nouveau', label: `Lier à « ${t} »`, aide: 'Note à créer', icone: 'plus', cible: t }] : trouves
    },
    choisir: (e, r, item) => { if (item.cible) e.chain().focus().deleteRange(r).insertContent([{ type: 'lienNote', attrs: { cible: item.cible, libelle: null } }, { type: 'text', text: ' ' }]).run() },
    pilote,
  })

  const diese = suggestion<Prop>({
    nom: 'tag',
    char: '#',
    items: (q) => {
      if (!q) return []
      const t = q.toLowerCase()
      const trouves = filtrer(tags.map((x) => ({ label: x })), t).slice(0, 8).map((x) => ({ id: `t:${x.label}`, label: `#${x.label}`, tag: x.label }))
      return trouves.length === 1 && trouves[0].tag === t ? [] : trouves
    },
    choisir: (e, r, item) => { if (item.tag) e.chain().focus().deleteRange(r).insertContent(`#${item.tag} `).run() },
    pilote,
  })

  function publier() {
    if (!editor) return
    const md = versMarkdown(editor.getJSON())
    version++
    if (md === dernier) return
    dernier = md
    onchange(md)
  }

  async function insererFichiers(e: Editor, fichiers: File[], pos?: number) {
    let p = pos
    for (const f of fichiers) {
      const src = await joindre(f)
      if (!src) continue
      const n = { type: 'imageGriffon', attrs: { src, alt: f.type === 'application/pdf' ? f.name : '' } }
      if (p === undefined) {
        e.chain().focus().insertContent(n).run()
        p = e.state.selection.to
      } else { e.chain().insertContentAt(p, n).run(); p += 1 }
    }
    if (p === undefined || p === pos) return
    if (!e.state.doc.resolve(p).nodeAfter?.isTextblock) e.commands.insertContentAt(p, { type: 'paragraph' })
    e.commands.setTextSelection(p + 1)
  }

  const MARKDOWN_COLLE = /\n\s*\n|^\s*(#{1,6} |[-*+] |\d+[.)] |> |```|~~~|\|)|\[\[/m

  onMount(() => {
    dernier = versMarkdown(versDoc(contenu))
    editor = new Editor({
      element: hote,
      editable: !lectureSeule,
      content: versDoc(contenu),
      extensions: extensionsGriffon(vues({ modifiable: () => !!editor?.isEditable, existe, image, inclusion, apercu, listeTitres: liste, ouvrir, agrandir: (src, url, nom) => { agrandie = { src, url, nom } }, ouvrirPdf: platform.ouvrirFichier && ouvrirPdf, telecharger: telechargerFichier, refus: (src) => refusFichiers[src], reessayer: (src) => reessayerFichier(src), retirer: (src) => retirerFichier(src), tactile }, abonnes), [
        Placeholder.configure({
          includeChildren: true,
          placeholder: ({ node, editor: e }) => (node.type.name === 'heading' ? `Titre ${node.attrs.level}` : node.type.name === 'paragraph' ? (e.isEmpty ? 'Écris ici, ou tape « / » pour insérer un bloc' : 'Tape « / » pour les commandes') : ''),
        }),
        TagsGriffon,
        RaccourcisGriffon,
        diagrammes(),
        slash,
        crochets,
        diese,
        FileHandler.configure({
          allowedMimeTypes: TYPES_FICHIER,
          onPaste: (e, fichiers) => void insererFichiers(e, fichiers),
          onDrop: (e, fichiers, pos) => void insererFichiers(e, fichiers, pos),
        }),
        BubbleMenu.configure({
          element: bulle ?? null,
          options: { placement: 'top', offset: 8, flip: true, shift: { padding: 8 } },
          shouldShow: ({ editor: e, state, from, to }) => {
            if (!e.isEditable || state.selection instanceof NodeSelection) return false
            if (from === to) return e.isActive('link')
            if (tactile) return false
            if (e.isActive('codeBlock') || e.isActive('brut')) return false
            return !!state.doc.textBetween(from, to).trim()
          },
        }),
      ]),
      editorProps: {
        attributes: { class: 'grf-prose', 'aria-label': 'Contenu de la note', role: 'textbox', 'aria-multiline': 'true' },
        scrollMargin: { top: 80, bottom: 120, left: 0, right: 0 },
        scrollThreshold: { top: 80, bottom: 120, left: 0, right: 0 },
        handleClick: (_view, _pos, ev) => {
          const t = ev.target as HTMLElement
          const tag = t.closest<HTMLElement>('.grf-tag[data-tag]')
          if (tag && (!editor?.isEditable || ev.ctrlKey || ev.metaKey)) { ouvrir(`${LIEN_TAG}${encodeURIComponent(tag.dataset.tag ?? '')}`); return true }
          const a = t.closest<HTMLAnchorElement>('a[href]')
          if (a && !a.closest('[data-node-view-wrapper], .grf-carte, .grf-inclusion') && !a.classList.contains('grf-lien')) {
            if (editor?.isEditable && !(ev.ctrlKey || ev.metaKey)) return false
            ev.preventDefault()
            ouvrir(a.getAttribute('href') ?? '')
            return true
          }
          return false
        },
        handlePaste: (_view, ev) => {
          const d = ev.clipboardData
          if (!d || d.files.length || d.types.includes('text/html')) return false
          const texte = d.getData('text/plain')
          if (!texte || !MARKDOWN_COLLE.test(texte) || editor?.isActive('codeBlock')) return false
          const doc = versDoc(texte)
          editor?.chain().focus().insertContent(doc.content ?? []).run()
          return true
        },
      },
      onUpdate: publier,
      onSelectionUpdate: () => { version++ },
      onFocus: () => { focus = true },
      onBlur: ({ event }) => {
        const vers = event.relatedTarget as Node | null
        if (vers && (cadre?.contains(vers) || bulle?.contains(vers) || barre?.contains(vers))) return
        focus = false
        lien = null
      },
    })
  })

  onDestroy(() => { editor?.destroy() })

  $effect(() => {
    const c = contenu
    const e = editor
    if (!e || c === dernier) return
    const doc = versDoc(c)
    const md = versMarkdown(doc)
    if (md === dernier) return
    dernier = md
    const { from, to } = e.state.selection
    e.commands.setContent(doc, { emitUpdate: false })
    const max = e.state.doc.content.size
    if (e.isFocused) e.commands.setTextSelection({ from: Math.min(from, max), to: Math.min(to, max) })
  })

  $effect(() => {
    const ro = lectureSeule
    if (editor && editor.isEditable === ro) { editor.setEditable(!ro); abonnes.notifier() }
  })

  $effect(() => {
    titres
    refusFichiers
    abonnes.notifier()
  })

  $effect(() => {
    if (!tactile || !focus || typeof visualViewport === 'undefined' || !visualViewport) return
    const vv = visualViewport
    const maj = () => { clavier = Math.max(0, window.innerHeight - vv.height - vv.offsetTop) }
    maj()
    vv.addEventListener('resize', maj)
    vv.addEventListener('scroll', maj)
    return () => { vv.removeEventListener('resize', maj); vv.removeEventListener('scroll', maj) }
  })

  export function focaliser() {
    editor?.commands.focus('start')
  }

  let oublierDictee = () => {}

  export function dicter() {
    const e = editor
    oublierDictee()
    if (!e || !e.isEditable) return () => false
    if (!e.isFocused) e.commands.focus('end')
    if (!e.state.selection.$from.parent.isTextblock) e.chain().insertContentAt(e.state.selection.to, { type: 'paragraph' }).setTextSelection(e.state.selection.to + 1).run()
    let { from, to } = e.state.selection
    const espace = /\S/.test(from > 1 ? e.state.doc.textBetween(from - 1, from) : '') ? ' ' : ''
    let touche = false
    const suivre = ({ transaction: t }: { transaction: Transaction }) => {
      if (!t.docChanged || t.getMeta('dictee')) return
      for (const m of t.mapping.maps) {
        m.forEach((debut, fin) => { if (debut < to && fin > from) touche = true })
        from = m.map(from, 1)
        to = Math.max(from, m.map(to, -1))
      }
    }
    e.on('transaction', suivre)
    oublierDictee = () => { e.off('transaction', suivre) }
    return (texte: string) => {
      if (e.isDestroyed || !e.isEditable || touche) return false
      const insere = texte && espace + texte
      e.view.dispatch(e.state.tr.insertText(insere, from, to).setMeta('dictee', true).scrollIntoView())
      to = from + insere.length
      return true
    }
  }

  function fichiersChoisis(ev: Event) {
    const input = ev.currentTarget as HTMLInputElement
    const fichiers = [...(input.files ?? [])]
    input.value = ''
    if (editor && fichiers.length) void insererFichiers(editor, fichiers)
  }

  function blocSous(y: number): { pos: number; dom: HTMLElement } | null {
    const e = editor
    if (!e) return null
    const r = e.view.dom.getBoundingClientRect()
    const c = e.view.posAtCoords({ left: r.left + 12, top: y })
    if (!c) return null
    const doc = e.state.doc
    let pos: number | null = null
    if (c.inside >= 0) {
      const ri = doc.resolve(c.inside)
      if (ri.depth === 0) pos = c.inside
    }
    if (pos === null) {
      const rp = doc.resolve(c.inside >= 0 ? c.inside + 1 : c.pos)
      for (let d = rp.depth; d >= 1 && pos === null; d--) {
        const t = rp.node(d).type.name
        if (t === 'listItem' || t === 'taskItem') pos = rp.before(d)
      }
      if (pos === null && rp.depth >= 1) pos = rp.before(1)
    }
    if (pos === null) return null
    const dom = e.view.nodeDOM(pos)
    return dom instanceof HTMLElement ? { pos, dom } : null
  }

  function survol(ev: MouseEvent) {
    if (tactile || !editor?.isEditable || !cadre) return
    if ((ev.target as HTMLElement).closest('.grf-poignee-bloc')) return
    const b = blocSous(ev.clientY)
    if (!b) { poignee = null; return }
    const rc = cadre.getBoundingClientRect()
    const rb = b.dom.getBoundingClientRect()
    const style = getComputedStyle(b.dom)
    const ligne = Number.parseFloat(style.lineHeight) || 24
    const marge = Number.parseFloat(style.paddingTop) || 0
    poignee = { pos: b.pos, haut: rb.top - rc.top + marge + Math.max(0, (Math.min(ligne, rb.height) - 24) / 2), gauche: rb.left - rc.left }
  }

  function noeudPoignee() {
    const e = editor
    const p = poignee
    if (!e || !p) return null
    const node = e.state.doc.nodeAt(p.pos)
    return node ? { e, p, node } : null
  }

  function ajouterSous() {
    const x = noeudPoignee()
    if (!x) return
    const rp = x.e.state.doc.resolve(x.p.pos)
    const racine = rp.depth === 0 ? x.p.pos : rp.before(1)
    const n = x.e.state.doc.nodeAt(racine)
    if (!n) return
    const apres = racine + n.nodeSize
    x.e.chain().insertContentAt(apres, { type: 'paragraph' }).setTextSelection(apres + 1).insertContent('/').focus().run()
  }

  function glisser(ev: DragEvent) {
    const x = noeudPoignee()
    if (!x || !ev.dataTransfer) return
    const { view } = x.e
    const sel = NodeSelection.create(view.state.doc, x.p.pos)
    view.dispatch(view.state.tr.setSelection(sel))
    const dom = view.nodeDOM(x.p.pos)
    ev.dataTransfer.effectAllowed = 'move'
    ev.dataTransfer.setData('text/plain', x.node.textContent)
    if (dom instanceof HTMLElement) ev.dataTransfer.setDragImage(dom, 0, 0)
    view.dragging = { slice: sel.content(), move: true }
  }

  function selectionnerDans(e: Editor, pos: number) {
    const node = e.state.doc.nodeAt(pos)
    if (!node) return
    if (node.isAtom || !node.isBlock || node.type.name === 'table') e.view.dispatch(e.state.tr.setSelection(NodeSelection.create(e.state.doc, pos)))
    else e.view.dispatch(e.state.tr.setSelection(TextSelection.near(e.state.doc.resolve(pos + 1))))
  }

  function menuPoignee(el: HTMLElement) {
    const x = noeudPoignee()
    if (!x) return
    const { e, p, node } = x
    const transformer = (f: () => void) => () => { selectionnerDans(e, p.pos); f() }
    const items: MenuItem[] = node.isAtom || node.type.name === 'table'
      ? []
      : [
          { label: 'En texte', run: transformer(() => e.chain().focus().clearNodes().run()) },
          { label: 'En titre 1', run: transformer(() => e.chain().focus().setHeading({ level: 1 }).run()) },
          { label: 'En titre 2', run: transformer(() => e.chain().focus().setHeading({ level: 2 }).run()) },
          { label: 'En titre 3', run: transformer(() => e.chain().focus().setHeading({ level: 3 }).run()) },
          { label: 'En liste à puces', run: transformer(() => e.chain().focus().toggleBulletList().run()) },
          { label: 'En liste numérotée', run: transformer(() => e.chain().focus().toggleOrderedList().run()) },
          { label: 'En tâches', run: transformer(() => e.chain().focus().toggleTaskList().run()) },
          { label: 'En citation', run: transformer(() => e.chain().focus().toggleBlockquote().run()) },
          { label: 'En code', run: transformer(() => e.chain().focus().toggleCodeBlock().run()) },
        ]
    items.push(
      { label: 'Dupliquer', sep: items.length > 0, run: () => e.chain().focus().insertContentAt(p.pos + node.nodeSize, node.toJSON()).run() },
      { label: 'Supprimer', danger: true, run: () => { e.chain().focus().deleteRange({ from: p.pos, to: p.pos + node.nodeSize }).run(); poignee = null } },
    )
    menuFrom(el, items)
  }

  const actif = (nom: string, attrs?: Record<string, unknown>) => { version; return !!editor?.isActive(nom, attrs) }
  const surLien = $derived.by(() => { version; return !!editor && editor.state.selection.empty && editor.isActive('link') })
  const hrefActif = $derived.by(() => { version; return surLien ? String(editor?.getAttributes('link').href ?? '') : '' })
  const peut = (f: (e: Editor) => boolean) => { version; return !!editor && f(editor) }

  function basculerLien() {
    const e = editor
    if (!e) return
    if (lien) { lien = null; return }
    lien = { href: e.getAttributes('link').href ?? '' }
    void tick().then(() => (tactile ? barre : bulle)?.querySelector<HTMLInputElement>('.grf-bulle-lien input')?.focus())
  }

  function validerLien(href: string) {
    const e = editor
    if (!e) return
    const h = href.trim()
    const url = h && !/^[a-z]+:|^#\//i.test(h) ? `https://${h}` : h
    if (!url) e.chain().focus().extendMarkRange('link').unsetLink().run()
    else e.chain().focus().extendMarkRange('link').setLink({ href: url }).run()
    lien = null
  }

  function enLienNote() {
    const e = editor
    if (!e) return
    const { from, to } = e.state.selection
    const t = e.state.doc.textBetween(from, to).trim()
    if (t) e.chain().focus().insertContentAt({ from, to }, { type: 'lienNote', attrs: { cible: t, libelle: null } }).run()
  }

  function commandeMobile(f: (e: Editor) => void) {
    return (ev: Event) => { ev.preventDefault(); if (editor) f(editor) }
  }

  function slashMobile(e: Editor) {
    const { from } = e.state.selection
    const avant = from > 1 ? e.state.doc.textBetween(Math.max(0, from - 1), from) : ''
    e.chain().focus().insertContent(avant && !/\s/.test(avant) ? ' /' : '/').run()
  }

  type Outil = { label: string; icone: IconName; run: (e: Editor) => void; on?: () => boolean; ok?: () => boolean }
  const marques: Outil[] = [
    { label: 'Gras', icone: 'gras', run: (e) => e.chain().focus().toggleBold().run(), on: () => actif('bold') },
    { label: 'Italique', icone: 'italique', run: (e) => e.chain().focus().toggleItalic().run(), on: () => actif('italic') },
    { label: 'Surligné', icone: 'surligne', run: (e) => e.chain().focus().toggleMark('surligne').run(), on: () => actif('surligne') },
    { label: 'Barré', icone: 'barre', run: (e) => e.chain().focus().toggleStrike().run(), on: () => actif('strike') },
    { label: 'Lien', icone: 'lien', run: () => basculerLien(), on: () => actif('link') },
  ]
  const outils: Outil[] = [
    { label: 'Insérer un bloc', icone: 'plus', run: slashMobile },
    { label: 'Tâches', icone: 'tache', run: (e) => e.chain().focus().toggleTaskList().run(), on: () => actif('taskList') },
    { label: 'Liste à puces', icone: 'list', run: (e) => e.chain().focus().toggleBulletList().run(), on: () => actif('bulletList') },
    { label: 'Titre', icone: 'titre', run: (e) => e.chain().focus().toggleHeading({ level: 2 }).run(), on: () => actif('heading') },
    { label: 'Gras', icone: 'gras', run: (e) => e.chain().focus().toggleBold().run(), on: () => actif('bold') },
    { label: 'Italique', icone: 'italique', run: (e) => e.chain().focus().toggleItalic().run(), on: () => actif('italic') },
    { label: 'Désindenter', icone: 'desindente', run: (e) => { if (!e.chain().focus().liftListItem('taskItem').run()) e.chain().focus().liftListItem('listItem').run() }, ok: () => peut((e) => e.can().liftListItem('listItem') || e.can().liftListItem('taskItem')) },
    { label: 'Indenter', icone: 'retrait', run: (e) => { if (!e.chain().focus().sinkListItem('taskItem').run()) e.chain().focus().sinkListItem('listItem').run() }, ok: () => peut((e) => e.can().sinkListItem('listItem') || e.can().sinkListItem('taskItem')) },
    { label: 'Lien vers une note', icone: 'griffon', run: (e) => e.chain().focus().insertContent('[[').run() },
    { label: 'Annuler', icone: 'annule', run: (e) => e.chain().focus().undo().run(), ok: () => peut((e) => e.can().undo()) },
    { label: 'Rétablir', icone: 'retablis', run: (e) => e.chain().focus().redo().run(), ok: () => peut((e) => e.can().redo()) },
    { label: 'Fermer le clavier', icone: 'clavier', run: (e) => e.commands.blur() },
  ]
  const choisi = $derived.by(() => { version; return !!editor && !editor.state.selection.empty })
  const barreOutils = $derived(choisi ? [...marques, ...outils.slice(-3)] : outils)
</script>

<input bind:this={choixFichier} type="file" accept={TYPES_FICHIER.join(',')} multiple hidden onchange={fichiersChoisis} />
<datalist id={liste}>{#each titres as t (t)}<option value={t}></option>{/each}</datalist>

<div class="grf-editeur" class:grf-lecture={lectureSeule} class:grf-tactile={tactile} bind:this={cadre} role="presentation" onmousemove={survol} onmouseleave={() => (poignee = null)}>
  <div bind:this={hote} class="grf-hote"></div>
  {#if poignee && !lectureSeule}
    <div class="grf-poignee-bloc" style:top="{poignee.haut}px" style:left="{poignee.gauche}px">
      <button type="button" class="grf-poignee-btn" aria-label="Ajouter un bloc dessous" title="Ajouter un bloc dessous" onclick={ajouterSous}><Icon name="plus" size={16} /></button>
      <button type="button" class="grf-poignee-btn" aria-label="Options du bloc" title="Glisser pour déplacer, cliquer pour les options" draggable="true" ondragstart={glisser} ondragend={() => (poignee = null)} onclick={(e) => menuPoignee(e.currentTarget)}><Icon name="poignee" size={16} /></button>
    </div>
  {/if}
</div>

{#snippet champLien()}
  <form class="grf-bulle-lien" onsubmit={(e) => { e.preventDefault(); validerLien(new FormData(e.currentTarget).get('href')?.toString() ?? '') }}>
    <input name="href" type="text" inputmode="url" autocapitalize="off" value={lien?.href ?? hrefActif} placeholder="https://…" aria-label="Adresse du lien" onkeydown={(e) => { if (e.key === 'Escape') { e.preventDefault(); lien = null; editor?.commands.focus() } }} />
    <button type="submit" class="grf-bulle-btn" aria-label="Valider le lien"><Icon name="ok" size={16} /></button>
    {#if lien?.href || hrefActif}
      <button type="button" class="grf-bulle-btn" aria-label="Ouvrir le lien" onclick={() => ouvrir(lien?.href || hrefActif)}><Icon name="external" size={16} /></button>
      <button type="button" class="grf-bulle-btn" aria-label="Retirer le lien" onclick={() => validerLien('')}><Icon name="x" size={16} /></button>
    {/if}
  </form>
{/snippet}

<div bind:this={bulle} class="grf-bulle" role="toolbar" aria-label="Mise en forme">
  {#if (lien || surLien) && !tactile}
    {@render champLien()}
  {:else if !tactile || surLien}
    <button type="button" class="grf-bulle-btn" class:on={actif('bold')} aria-pressed={actif('bold')} aria-label="Gras" title="Gras (Ctrl+B)" onmousedown={(e) => e.preventDefault()} onclick={() => editor?.chain().focus().toggleBold().run()}><Icon name="gras" size={16} /></button>
    <button type="button" class="grf-bulle-btn" class:on={actif('italic')} aria-pressed={actif('italic')} aria-label="Italique" title="Italique (Ctrl+I)" onmousedown={(e) => e.preventDefault()} onclick={() => editor?.chain().focus().toggleItalic().run()}><Icon name="italique" size={16} /></button>
    <button type="button" class="grf-bulle-btn" class:on={actif('strike')} aria-pressed={actif('strike')} aria-label="Barré" title="Barré (Ctrl+Maj+S)" onmousedown={(e) => e.preventDefault()} onclick={() => editor?.chain().focus().toggleStrike().run()}><Icon name="barre" size={16} /></button>
    <button type="button" class="grf-bulle-btn" class:on={actif('surligne')} aria-pressed={actif('surligne')} aria-label="Surligné" title="Surligné (Ctrl+Maj+H)" onmousedown={(e) => e.preventDefault()} onclick={() => editor?.chain().focus().toggleMark('surligne').run()}><Icon name="surligne" size={16} /></button>
    <button type="button" class="grf-bulle-btn" class:on={actif('code')} aria-pressed={actif('code')} aria-label="Code" title="Code (Ctrl+E)" onmousedown={(e) => e.preventDefault()} onclick={() => editor?.chain().focus().toggleCode().run()}><Icon name="codeligne" size={16} /></button>
    <span class="grf-bulle-sep" aria-hidden="true"></span>
    <button type="button" class="grf-bulle-btn" class:on={actif('link')} aria-pressed={actif('link')} aria-label="Lien" title="Lien" onmousedown={(e) => e.preventDefault()} onclick={basculerLien}><Icon name="lien" size={16} /></button>
    <button type="button" class="grf-bulle-btn" aria-label="Lien vers une note" title="Transformer en lien vers une note" onmousedown={(e) => e.preventDefault()} onclick={enLienNote}><Icon name="griffon" size={16} /></button>
  {/if}
</div>

{#if menu && menu.items.length}
  <div bind:this={popup} class="grf-suggestions" role="listbox" aria-label={menu.nom === 'commandes' ? 'Insérer un bloc' : menu.nom === 'tag' ? 'Mots-clés' : 'Notes'}>
    {#each menu.items as it, k (it.id)}
      <button type="button" role="option" tabindex="-1" aria-selected={k === menu.index} class:grf-choisi={k === menu.index} onmousedown={(e) => e.preventDefault()} onmouseenter={() => { if (menu) menu.index = k }} onclick={() => menu?.choisir(it)}>
        {#if it.icone}<span class="grf-suggestion-ico"><Icon name={it.icone as IconName} size={16} /></span>{/if}
        <span class="grf-suggestion-texte"><span>{it.label}</span>{#if it.aide}<small>{it.aide}</small>{/if}</span>
      </button>
    {/each}
  </div>
{/if}

{#if tactile && focus && !lectureSeule}
  <div bind:this={barre} class="grf-outils" role="toolbar" aria-label="Outils d’écriture" style:bottom="{clavier}px">
    {#if lien}
      {@render champLien()}
    {:else}
      {#if dictee}<BoutonDictee {dictee} commencer={dicter} class="grf-outil" />{/if}
      {#each barreOutils as o (o.label)}
        <button type="button" class="grf-outil" class:on={o.on?.()} aria-label={o.label} aria-pressed={o.on ? o.on() : undefined} disabled={o.ok ? !o.ok() : false} onpointerdown={commandeMobile(o.run)} onclick={(e) => e.preventDefault()}><Icon name={o.icone} size={20} /></button>
      {/each}
    {/if}
  </div>
{/if}

{#if agrandie}
  {@const a = agrandie}
  <Lightbox src={a.url} name={a.nom || 'Image'} onclose={() => (agrandie = null)}>
    {#snippet action()}<button class="lightbox-ib" aria-label="Télécharger" title="Télécharger" onclick={() => void telechargerImage(a.src, a.nom)}><Icon name="telecharge" size={18} /></button>{/snippet}
  </Lightbox>
{/if}
