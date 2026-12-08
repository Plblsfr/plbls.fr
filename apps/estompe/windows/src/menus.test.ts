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

  it('propose l’édition dans un champ de saisie', () => {
    document.body.innerHTML = '<textarea>bonjour</textarea>'
    const t = document.querySelector('textarea')!
    expect(libelles(t)).toEqual(['Annuler', 'Coller', 'Tout sélectionner'])
    t.setSelectionRange(0, 3)
    expect(libelles(t)).toEqual(['Annuler', 'Couper', 'Copier', 'Coller', 'Tout sélectionner'])
    droit(t)
    expect(ctxmenu.at).toMatchObject({ x: 10, y: 20, opener: t })
  })

  it('ne coupe ni ne copie un mot de passe et ne modifie pas un champ en lecture seule', () => {
    document.body.innerHTML = '<input type="password" value="secret"><input readonly value="lu">'
    const [mdp, lu] = document.querySelectorAll('input')
    mdp.setSelectionRange(0, 3)
    expect(libelles(mdp)).toEqual(['Annuler', 'Coller', 'Tout sélectionner'])
    lu.setSelectionRange(0, 2)
    expect(libelles(lu)).toEqual(['Copier', 'Tout sélectionner'])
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
