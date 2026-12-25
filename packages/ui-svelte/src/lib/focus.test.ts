import { describe, expect, it } from 'vitest'
import { bouclerTab, pieger, surcoucheOuverte } from './focus'

const tab = (shiftKey = false) => new KeyboardEvent('keydown', { key: 'Tab', shiftKey, bubbles: true, cancelable: true })

describe('focus', () => {
  it('garde la tabulation dans la boîte, dans les deux sens', () => {
    document.body.innerHTML = '<div id="b"><button id="u">1</button><button disabled>x</button><div hidden><button>c</button></div><input id="d"></div>'
    const boite = document.getElementById('b')!
    document.getElementById('d')!.focus()
    const e = tab()
    bouclerTab(e, boite)
    expect(e.defaultPrevented).toBe(true)
    expect(document.activeElement?.id).toBe('u')
    bouclerTab(tab(true), boite)
    expect(document.activeElement?.id).toBe('d')
  })

  it('pieger installe et retire la boucle', () => {
    document.body.innerHTML = '<div id="b"><button id="u">1</button><button id="v">2</button></div>'
    const boite = document.getElementById('b')!
    const action = pieger(boite)
    document.getElementById('v')!.focus()
    document.activeElement!.dispatchEvent(tab())
    expect(document.activeElement?.id).toBe('u')
    action.destroy()
    const e = tab()
    document.activeElement!.dispatchEvent(e)
    expect(e.defaultPrevented).toBe(false)
  })

  it('pieger prend le curseur à l’ouverture et le rend à la fermeture', () => {
    document.body.innerHTML = '<button id="a">ouvrir</button><div id="b"><button id="u">1</button></div>'
    const [ouvrir, boite] = [document.getElementById('a')!, document.getElementById('b')!]
    ouvrir.focus()
    const action = pieger(boite)
    expect(document.activeElement).toBe(boite)
    document.getElementById('u')!.focus()
    action.destroy()
    expect(document.activeElement).toBe(ouvrir)
  })

  it('repère une modale, une boîte modale ou un menu ouvert', () => {
    document.body.innerHTML = '<main></main>'
    expect(surcoucheOuverte()).toBe(false)
    document.body.innerHTML = '<div role="menu"></div>'
    expect(surcoucheOuverte()).toBe(true)
    document.body.innerHTML = '<div aria-modal="true"></div>'
    expect(surcoucheOuverte()).toBe(true)
  })
})
