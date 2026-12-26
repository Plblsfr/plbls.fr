import { menuFrom } from '@plbls/ui-svelte'
import type { NodeViewRenderer, NodeViewRendererProps } from '@tiptap/core'
import type { Node as PMNode } from '@tiptap/pm/model'
import { mount, unmount } from 'svelte'
import GriffonEcheance from './GriffonEcheance.svelte'
import GriffonPdf from './GriffonPdf.svelte'
import GriffonRefus from './GriffonRefus.svelte'
import type { RefusFichier } from './depot'
import { CALLOUTS, ECHEANCE } from './format'
import { estPdf, hrefLienNote, titreDuLien, type Vues } from './schema'

export interface Inclusion { titre: string; apercu: string; href: string }
export interface Apercu { title: string; description?: string; site?: string }

export interface Contexte {
  modifiable: () => boolean
  existe: (titre: string) => boolean
  image: (src: string) => Promise<string | null>
  inclusion: (titre: string) => Inclusion | null
  apercu: (url: string) => Promise<Apercu | null>
  listeTitres: string
  ouvrir: (href: string) => void
  agrandir: (src: string, url: string, nom: string) => void
  ouvrirPdf?: (src: string, nom: string) => Promise<void>
  telecharger: (src: string, nom: string) => Promise<void>
  refus: (src: string) => RefusFichier | undefined
  reessayer: (src: string) => void
  retirer: (src: string) => void
  tactile: boolean
}

type Rafraichir = () => void

export class Abonnes {
  private liste = new Set<Rafraichir>()
  ajouter(f: Rafraichir) { this.liste.add(f); return () => { this.liste.delete(f) } }
  notifier() { for (const f of this.liste) f() }
}

const el = <K extends keyof HTMLElementTagNameMap>(tag: K, classe = '', texte = ''): HTMLElementTagNameMap[K] => {
  const n = document.createElement(tag)
  if (classe) n.className = classe
  if (texte) n.textContent = texte
  return n
}

const libelleCallout = (g: string) => CALLOUTS.find((c) => c.genre === g)?.label ?? g
const dateCourte = (d: string) => (/^\d{4}-\d{2}-\d{2}$/.test(d) ? new Date(`${d}T12:00:00`).toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' }) : d)
const aujourdhui = () => new Date().toISOString().slice(0, 10)

function majAttrs(p: NodeViewRendererProps, attrs: Record<string, unknown>) {
  const pos = typeof p.getPos === 'function' ? p.getPos() : undefined
  if (typeof pos !== 'number') return
  const { view } = p.editor
  const node = view.state.doc.nodeAt(pos)
  if (!node) return
  view.dispatch(view.state.tr.setNodeMarkup(pos, undefined, { ...node.attrs, ...attrs }))
}

function champ(placeholder: string, label: string, valeur: string, liste?: string) {
  const i = el('input', 'grf-noeud-champ')
  i.placeholder = placeholder
  i.setAttribute('aria-label', label)
  i.value = valeur
  if (liste) i.setAttribute('list', liste)
  return i
}

const arretSurChamp = (dom: HTMLElement) => (e: Event) => {
  const t = e.target as HTMLElement | null
  return !!t && t !== dom && !!t.closest('input, button, select, textarea')
}

export function vues(ctx: Contexte, abonnes: Abonnes): Vues {
  const lienNote: NodeViewRenderer = (p) => {
    const a = el('a', 'grf-lien')
    a.contentEditable = 'false'
    let node = p.node
    const rendre = () => {
      const { cible, libelle } = node.attrs as { cible: string; libelle: string | null }
      a.textContent = libelle || cible
      a.href = hrefLienNote(cible)
      a.classList.toggle('grf-absent', !ctx.existe(titreDuLien(cible)))
    }
    rendre()
    a.addEventListener('click', (e) => { e.preventDefault(); ctx.ouvrir(a.getAttribute('href') ?? '') })
    const fin = abonnes.ajouter(rendre)
    return {
      dom: a,
      update: (n: PMNode) => { if (n.type !== node.type) return false; node = n; rendre(); return true },
      destroy: fin,
      ignoreMutation: () => true,
    }
  }

  const echeance: NodeViewRenderer = (p) => {
    const span = el('span', 'grf-echeance-puce')
    span.contentEditable = 'false'
    let node = p.node
    const date = () => String(node.attrs.date ?? '')
    const champ = mount(GriffonEcheance, { target: span, props: { date: date(), modifiable: ctx.modifiable(), format: (d: string) => `${ECHEANCE} ${dateCourte(d)}`, onchange: (d: string) => majAttrs(p, { date: d }) } })
    const rendre = () => {
      const d = date()
      champ.maj(d, ctx.modifiable())
      span.title = `Échéance : ${d}`
      span.classList.toggle('grf-retard', !!d && d < aujourdhui())
    }
    rendre()
    const fin = abonnes.ajouter(rendre)
    return {
      dom: span,
      update: (n: PMNode) => { if (n.type !== node.type) return false; node = n; rendre(); return true },
      destroy: () => { fin(); void unmount(champ) },
      stopEvent: arretSurChamp(span),
      ignoreMutation: () => true,
    }
  }

  const callout: NodeViewRenderer = (p) => {
    const aside = el('aside', 'grf-callout')
    const tete = el('header', 'grf-callout-tete')
    tete.contentEditable = 'false'
    const genre = el('button', 'grf-callout-genre')
    genre.type = 'button'
    const titre = champ('Titre de l’encadré', 'Titre de l’encadré', '')
    const titreLu = el('strong')
    const plier = el('button', 'grf-ib-mini grf-callout-plier')
    plier.type = 'button'
    const repli = el('button', 'grf-ib-mini grf-callout-repli')
    repli.type = 'button'
    const corps = el('div', 'grf-callout-corps')
    tete.append(genre, titre, titreLu, plier, repli)
    aside.append(tete, corps)
    let node = p.node
    let ouvert: boolean | null = null
    const rendre = () => {
      const { genre: g, titre: t, repli: r } = node.attrs as { genre: string; titre: string; repli: string }
      const modifiable = ctx.modifiable()
      aside.dataset.genre = g
      genre.textContent = libelleCallout(g)
      genre.hidden = !modifiable
      titre.hidden = !modifiable
      if (document.activeElement !== titre) titre.value = t
      titreLu.hidden = modifiable
      titreLu.textContent = t || libelleCallout(g)
      const replie = r !== '' && !(ouvert ?? r === '+')
      plier.hidden = r === ''
      plier.textContent = replie ? '▸' : '▾'
      plier.setAttribute('aria-label', replie ? 'Déplier' : 'Replier')
      plier.setAttribute('aria-expanded', String(!replie))
      repli.hidden = !modifiable
      repli.textContent = r === '' ? '⊟' : r === '-' ? '−' : '+'
      repli.title = r === '' ? 'Rendre repliable' : r === '-' ? 'Replié par défaut (cliquer : déplié par défaut)' : 'Déplié par défaut (cliquer : non repliable)'
      repli.setAttribute('aria-label', repli.title)
      corps.hidden = replie
    }
    rendre()
    genre.addEventListener('click', () => menuFrom(genre, CALLOUTS.map((c) => ({ label: c.label, checked: c.genre === node.attrs.genre, run: () => majAttrs(p, { genre: c.genre }) }))))
    titre.addEventListener('input', () => majAttrs(p, { titre: titre.value }))
    titre.addEventListener('keydown', (e) => {
      if (e.key !== 'Enter' && e.key !== 'ArrowDown') return
      e.preventDefault()
      const pos = typeof p.getPos === 'function' ? p.getPos() : undefined
      if (typeof pos === 'number') p.editor.chain().focus(pos + 2).run()
    })
    plier.addEventListener('click', () => { ouvert = corps.hidden === true; rendre() })
    repli.addEventListener('click', () => majAttrs(p, { repli: node.attrs.repli === '' ? '-' : node.attrs.repli === '-' ? '+' : '' }))
    const fin = abonnes.ajouter(rendre)
    return {
      dom: aside,
      contentDOM: corps,
      update: (n: PMNode) => { if (n.type !== node.type) return false; node = n; rendre(); return true },
      stopEvent: (e) => tete.contains(e.target as Node),
      ignoreMutation: (m) => m.type !== 'selection' && tete.contains(m.target),
      destroy: fin,
    }
  }

  const inclusion: NodeViewRenderer = (p) => {
    const div = el('div', 'grf-inclusion')
    div.contentEditable = 'false'
    const input = champ('Titre de la note à inclure', 'Note incluse', '', ctx.listeTitres)
    const carte = el('div', 'grf-inclusion-carte')
    div.append(input, carte)
    let node = p.node
    let choisi = false
    const rendre = () => {
      const cible = String(node.attrs.cible ?? '')
      input.hidden = !(ctx.modifiable() && (choisi || !cible))
      if (document.activeElement !== input) input.value = cible
      carte.replaceChildren()
      const n = cible ? ctx.inclusion(cible) : null
      if (n) {
        const tete = el('a', 'grf-inclusion-tete', n.titre)
        tete.href = n.href
        tete.addEventListener('click', (e) => { e.preventDefault(); ctx.ouvrir(n.href) })
        carte.append(tete, el('p', 'grf-inclusion-texte', n.apercu || 'Note vide'))
      } else if (cible) carte.append(el('span', 'grf-absent', `Aucune note « ${cible} »`))
    }
    rendre()
    input.addEventListener('input', () => majAttrs(p, { cible: input.value }))
    const fin = abonnes.ajouter(rendre)
    return {
      dom: div,
      update: (n: PMNode) => { if (n.type !== node.type) return false; node = n; rendre(); return true },
      selectNode: () => { choisi = true; div.classList.add('grf-choisi'); rendre() },
      deselectNode: () => { choisi = false; div.classList.remove('grf-choisi'); rendre() },
      stopEvent: arretSurChamp(div),
      ignoreMutation: () => true,
      destroy: fin,
    }
  }

  const apercus = new Map<string, Promise<Apercu | null>>()
  const apercuDe = (url: string) => {
    let pr = apercus.get(url)
    if (!pr) { pr = ctx.apercu(url).catch(() => null); apercus.set(url, pr) }
    return pr
  }

  const apercuLien: NodeViewRenderer = (p) => {
    const div = el('div', 'grf-carte')
    div.contentEditable = 'false'
    const input = champ('https://…', 'Adresse du lien', '')
    input.type = 'url'
    const carte = el('div')
    div.append(input, carte)
    let node = p.node
    let choisi = false
    let demande = ''
    const rendre = () => {
      const url = String(node.attrs.url ?? '')
      input.hidden = !(ctx.modifiable() && (choisi || !url))
      if (document.activeElement !== input) input.value = url
      if (demande === url) return
      demande = url
      carte.replaceChildren()
      if (!/^https?:\/\/\S+$/.test(url)) return
      const simple = el('a', '', url)
      simple.href = url
      carte.append(simple)
      void apercuDe(url).then((a) => {
        if (demande !== url) return
        const lien = el('a', 'grf-carte-lien')
        lien.href = url
        lien.append(el('strong', '', a?.title || url))
        if (a?.description) lien.append(el('span', '', a.description))
        let site = a?.site || ''
        if (!site) { try { site = new URL(url).hostname } catch { site = url } }
        lien.append(el('small', '', site))
        carte.replaceChildren(lien)
      })
    }
    rendre()
    carte.addEventListener('click', (e) => {
      const a = (e.target as HTMLElement).closest('a')
      if (!a) return
      e.preventDefault()
      ctx.ouvrir(a.href)
    })
    input.addEventListener('input', () => majAttrs(p, { url: input.value.trim() }))
    const fin = abonnes.ajouter(() => { demande = ''; rendre() })
    return {
      dom: div,
      update: (n: PMNode) => { if (n.type !== node.type) return false; node = n; rendre(); return true },
      selectNode: () => { choisi = true; div.classList.add('grf-choisi'); rendre() },
      deselectNode: () => { choisi = false; div.classList.remove('grf-choisi'); rendre() },
      stopEvent: arretSurChamp(div),
      ignoreMutation: () => true,
      destroy: fin,
    }
  }

  const imageGriffon: NodeViewRenderer = (p) => {
    const fig = el('figure', 'grf-figure')
    fig.contentEditable = 'false'
    const media = el('div', 'grf-figure-media')
    const legende = el('figcaption', 'grf-legende')
    const input = champ('Légende', 'Légende de l’image', '')
    fig.append(media, legende)
    let node = p.node
    let choisi = false
    let source = ''
    let piece: ReturnType<typeof mount> | null = null
    let refuse: RefusFichier | undefined
    let ouvert = false
    const retirer = () => {
      const pos = typeof p.getPos === 'function' ? p.getPos() : undefined
      if (typeof pos !== 'number') return
      ctx.retirer(source)
      p.editor.view.dispatch(p.editor.state.tr.delete(pos, pos + node.nodeSize))
    }
    const rendre = () => {
      const { src, alt } = node.attrs as { src: string; alt: string }
      const refus = ctx.refus(src)
      const modifiable = !!refus && ctx.modifiable()
      if (src !== source || refus !== refuse || modifiable !== ouvert) {
        source = src
        refuse = refus
        ouvert = modifiable
        if (piece) { void unmount(piece); piece = null }
        media.replaceChildren()
        if (refus) piece = mount(GriffonRefus, { target: media, props: { refus, ...(modifiable ? { reessayer: () => ctx.reessayer(src), retirer } : {}) } })
        else if (estPdf(src, alt)) piece = mount(GriffonPdf, { target: media, props: { nom: alt, ouvrir: ctx.ouvrirPdf && (() => ctx.ouvrirPdf!(src, alt)), telecharger: () => ctx.telecharger(src, alt) } })
        else if (/^https?:\/\//i.test(src)) media.append(el('span', 'grf-img-absente', `Image externe non chargée : ${src}`))
        else {
          const attente = el('span', 'grf-img-absente', 'Chargement de l’image…')
          media.append(attente)
          void ctx.image(src).then((u) => {
            if (source !== src || refuse) return
            if (!u) { attente.textContent = navigator.onLine ? 'Image introuvable' : 'Image indisponible hors ligne'; return }
            const img = el('img', 'grf-img')
            img.src = u
            img.alt = alt
            img.loading = 'lazy'
            img.tabIndex = 0
            img.setAttribute('role', 'button')
            const agrandir = () => ctx.agrandir(src, u, String(node.attrs.alt ?? ''))
            img.addEventListener('click', agrandir)
            img.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); agrandir() } })
            media.replaceChildren(img)
            rendre()
          })
        }
      }
      const img = media.querySelector('img')
      if (img) { img.alt = alt; img.setAttribute('aria-label', `Agrandir ${alt || 'l’image'}`) }
      const edition = ctx.modifiable() && choisi && !refus
      if (edition) {
        if (input.parentNode !== legende) legende.replaceChildren(input)
        if (document.activeElement !== input) input.value = alt
      } else legende.textContent = estPdf(src, alt) ? '' : alt
      legende.hidden = !edition && (!alt || !!refus || estPdf(src, alt))
    }
    rendre()
    input.addEventListener('input', () => majAttrs(p, { alt: input.value }))
    const fin = abonnes.ajouter(rendre)
    return {
      dom: fig,
      update: (n: PMNode) => { if (n.type !== node.type) return false; node = n; rendre(); return true },
      selectNode: () => { choisi = true; fig.classList.add('grf-choisi'); rendre() },
      deselectNode: () => { choisi = false; fig.classList.remove('grf-choisi'); rendre() },
      stopEvent: (e) => arretSurChamp(fig)(e) || (e.target instanceof HTMLImageElement && (ctx.tactile || e.type === 'keydown')),
      ignoreMutation: () => true,
      destroy: () => { fin(); if (piece) void unmount(piece) },
    }
  }

  const appelNote: NodeViewRenderer = (p) => {
    const sup = el('sup', 'grf-appel-note')
    sup.contentEditable = 'false'
    let node = p.node
    const rendre = () => {
      const id = String(node.attrs.id ?? '')
      sup.textContent = id
      sup.title = `Note ${id}`
      sup.dataset.appelNote = id
    }
    rendre()
    sup.addEventListener('click', (e) => {
      e.preventDefault()
      const id = String(node.attrs.id ?? '')
      const cible = [...p.editor.view.dom.querySelectorAll<HTMLElement>('.grf-def-note')].find((d) => d.dataset.id === id)
      cible?.scrollIntoView({ block: 'center', behavior: 'smooth' })
    })
    return {
      dom: sup,
      update: (n: PMNode) => { if (n.type !== node.type) return false; node = n; rendre(); return true },
      ignoreMutation: () => true,
    }
  }

  return { lienNote, echeance, callout, inclusion, apercuLien, imageGriffon, appelNote }
}
