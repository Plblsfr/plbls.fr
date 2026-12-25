import { Extension } from '@tiptap/core'
import type { Node as PMNode } from '@tiptap/pm/model'
import { Plugin, PluginKey } from '@tiptap/pm/state'
import { Decoration, DecorationSet } from '@tiptap/pm/view'
import DOMPurify from 'dompurify'
import { MERMAID } from './schema'

export type Rendu = (source: string) => Promise<string>

export const estDiagramme = (n: PMNode) => n.type.name === 'codeBlock' && String(n.attrs.language ?? '').trim().toLowerCase() === MERMAID

const sombre = () => {
  const t = document.documentElement.dataset.theme
  if (t === 'dark' || t === 'nuit' || t === 'oled') return true
  if (t && t !== 'auto') return false
  return typeof matchMedia === 'function' && matchMedia('(prefers-color-scheme: dark)').matches
}

let numero = 0
let theme = ''

export const nettoyerSchema = (svg: string) => DOMPurify.sanitize(svg, { USE_PROFILES: { svg: true, svgFilters: true } })

export const rendreMermaid: Rendu = async (source) => {
  const { default: mermaid } = await import('mermaid')
  const voulu = sombre() ? 'dark' : 'default'
  if (theme !== voulu) {
    mermaid.initialize({ startOnLoad: false, securityLevel: 'strict', theme: voulu, fontFamily: 'inherit', htmlLabels: false, flowchart: { htmlLabels: false } })
    theme = voulu
  }
  await mermaid.parse(source)
  const id = `grf-mermaid-${++numero}`
  try {
    const { svg } = await mermaid.render(id, source)
    return nettoyerSchema(svg)
  } finally {
    document.getElementById(`d${id}`)?.remove()
  }
}

function widget(source: string, cle: string, rendre: Rendu, cache: Map<string, Promise<string>>) {
  return () => {
    const div = document.createElement('div')
    div.className = 'grf-diagramme'
    div.contentEditable = 'false'
    if (!source.trim()) {
      div.textContent = 'Diagramme vide'
      div.classList.add('grf-diagramme-erreur')
      return div
    }
    div.textContent = 'Rendu du diagramme…'
    const lancer = () => {
      let p = cache.get(cle)
      if (!p) {
        p = rendre(source)
        cache.set(cle, p)
        p.catch(() => cache.delete(cle))
        if (cache.size > 50) cache.delete(cache.keys().next().value as string)
      }
      p.then((svg) => { div.innerHTML = svg; div.setAttribute('role', 'img'); div.setAttribute('aria-label', 'Diagramme') })
        .catch(() => {
          div.classList.add('grf-diagramme-erreur')
          div.textContent = 'Ce schéma ne peut pas être dessiné : vérifie le texte au-dessus.'
        })
    }
    if (cache.has(cle)) lancer()
    else setTimeout(() => { if (div.isConnected) lancer() }, 300)
    return div
  }
}

export function decorationsDiagrammes(doc: PMNode, rendre: Rendu, cache: Map<string, Promise<string>>): DecorationSet {
  const deco: Decoration[] = []
  const ton = sombre() ? 'sombre' : 'clair'
  doc.descendants((n, pos) => {
    if (!estDiagramme(n)) return
    const fin = pos + n.nodeSize
    deco.push(Decoration.node(pos, fin, { class: 'grf-diagramme-source' }))
    const cle = `${ton}:${n.textContent}`
    deco.push(Decoration.widget(fin, widget(n.textContent, cle, rendre, cache), { key: `mermaid:${cle}`, side: -1, ignoreSelection: true }))
    return false
  })
  return DecorationSet.create(doc, deco)
}

export function diagrammes(rendre: Rendu = rendreMermaid) {
  return Extension.create({
    name: 'diagrammesGriffon',
    addProseMirrorPlugins() {
      const cache = new Map<string, Promise<string>>()
      return [new Plugin({
        key: new PluginKey('diagrammesGriffon'),
        state: {
          init: (_, s) => decorationsDiagrammes(s.doc, rendre, cache),
          apply: (tr, ancien) => (tr.docChanged ? decorationsDiagrammes(tr.doc, rendre, cache) : ancien),
        },
        props: { decorations(state) { return this.getState(state) } },
      })]
    },
  })
}
