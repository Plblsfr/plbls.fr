import { ctxmenu } from '@plbls/ui-svelte'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { cibleDe, entrees, remplacerMenusNatifs } from './menus'

const droit = (el: Element) => {
  const e = new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 10, clientY: 20 })
  el.dispatchEvent(e)
  return e
}
const libelles = (el: Element) => entrees(cibleDe(el)).map((i) => i.label)

describe('menus contextuels de l’app Windows', () => {
  let retirer = () => {}
  beforeEach(() => {
    ctxmenu.at = null
    getSelection()?.removeAllRanges()
    retirer = remplacerMenusNatifs()
  })
  afterEach(() => {
    retirer()
    document.body.innerHTML = ''
  })

  it('bloque le menu natif sans rien ouvrir sur une zone neutre', () => {
    document.body.innerHTML = '<div><img src="https://chat.plbls.fr/a.png"><p>texte</p></div>'
    for (const t of ['img', 'p']) expect(droit(document.querySelector(t)!).defaultPrevented).toBe(true)
    expect(ctxmenu.at).toBeNull()
  })

  it('laisse le menu d’un composant qui a déjà répondu', () => {
    document.body.innerHTML = '<p>texte</p>'
    const p = document.querySelector('p')!
    p.addEventListener('contextmenu', (e) => e.preventDefault())
    droit(p)
    expect(ctxmenu.at).toBeNull()
  })

  it('laisse le menu natif dans un champ de saisie (coller, correction orthographique)', () => {
    document.body.innerHTML = '<textarea>bonjour</textarea><input type="password">'
    for (const t of ['textarea', 'input']) expect(droit(document.querySelector(t)!).defaultPrevented).toBe(false)
    expect(ctxmenu.at).toBeNull()
  })

  it('ignore les cases à cocher et les boutons', () => {
    document.body.innerHTML = '<input type="checkbox"><button>ok</button>'
    for (const t of ['input', 'button']) expect(libelles(document.querySelector(t)!)).toEqual([])
  })

  it('ouvre ou copie un lien externe', () => {
    document.body.innerHTML = '<a href="https://exemple.fr/page"><img></a><a href="mailto:a@b.fr">mail</a><a href="#/salon">interne</a>'
    expect(libelles(document.querySelector('img')!)).toEqual(['Ouvrir dans le navigateur', 'Copier le lien'])
    expect(libelles(document.querySelector('a[href^="mailto"]')!)).toEqual(['Ouvrir dans le navigateur', 'Copier l’adresse'])
    expect(libelles(document.querySelector('a[href^="#"]')!)).toEqual([])
  })

  it('copie le texte sélectionné hors des champs', () => {
    document.body.innerHTML = '<p>bonjour toi</p>'
    const p = document.querySelector('p')!
    getSelection()!.selectAllChildren(p)
    droit(p)
    expect(ctxmenu.at?.items.map((i) => i.label)).toEqual(['Copier'])
  })
})
