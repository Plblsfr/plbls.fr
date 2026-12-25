import { Editor } from '@tiptap/core'
import { describe, expect, it, vi } from 'vitest'
import { commandes } from './commandes'
import { diagrammes, nettoyerSchema } from './diagrammes'
import { renderMarkdown } from '../../lib/markdown'
import { extensionsGriffon, versDoc, versMarkdown } from './schema'

const monter = (md: string, rendre: (s: string) => Promise<string>) => {
  const element = document.createElement('div')
  document.body.append(element)
  return new Editor({ element, extensions: extensionsGriffon({}, [diagrammes(rendre)]), content: versDoc(md) })
}

describe('diagrammes Mermaid', () => {
  it('affiche le rendu sous un bloc mermaid seulement', async () => {
    const rendre = vi.fn(async (s: string) => `<svg data-source="${s.length}"><text>ok</text></svg>`)
    const e = monter('```mermaid\nflowchart LR\n  A --> B\n```\n\n```js\nlet a\n```', rendre)
    await vi.waitFor(() => expect(e.view.dom.querySelector('.grf-diagramme svg')).not.toBeNull())
    expect(e.view.dom.querySelectorAll('.grf-diagramme')).toHaveLength(1)
    expect(e.view.dom.querySelectorAll('pre.grf-diagramme-source')).toHaveLength(1)
    expect(rendre).toHaveBeenCalledWith('flowchart LR\n  A --> B')
    e.destroy()
  })

  it('garde les classes du schéma, que les messages retirent', () => {
    expect(nettoyerSchema('<svg><rect class="node"></rect></svg>')).toContain('class="node"')
    expect(renderMarkdown('[a](https://exemple.fr)')).toContain('target="_blank"')
  })

  it('signale un diagramme invalide', async () => {
    const e = monter('```mermaid\nnimporte quoi\n```', async () => { throw new Error('Parse error on line 1\ndétail') })
    await vi.waitFor(() => expect(e.view.dom.querySelector('.grf-diagramme-erreur')).toHaveTextContent('Ce schéma ne peut pas être dessiné'))
    e.destroy()
  })

  it('la commande Diagramme insère un bloc mermaid', () => {
    const e = monter('', async () => '<svg></svg>')
    const c = commandes({ joindre: () => {} }).find((x) => x.id === 'diagramme')!
    c.executer(e, { from: 1, to: 1 })
    expect(versMarkdown(e.getJSON())).toMatch(/^```mermaid\nflowchart LR\n/)
    e.destroy()
  })

  it('la commande Note de bas de page ajoute le renvoi et la note en fin de page', () => {
    const e = monter('Texte[^1]\n\n[^1]: une', async () => '')
    e.commands.setTextSelection(5)
    commandes({ joindre: () => {} }).find((x) => x.id === 'note-bas')!.executer(e, { from: 5, to: 5 })
    expect(versMarkdown(e.getJSON())).toBe('Text[^2]e[^1]\n\n[^1]: une\n\n[^2]:')
    expect(e.state.selection.$from.parent.type.name).toBe('definitionNote')
    e.destroy()
  })
})
