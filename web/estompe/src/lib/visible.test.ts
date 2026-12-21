import { afterEach, describe, expect, it, vi } from 'vitest'
import { quandVisible } from './visible'

type Rappel = (e: { isIntersecting: boolean }[]) => void

describe('quandVisible', () => {
  afterEach(() => vi.unstubAllGlobals())

  it('appelle tout de suite sans IntersectionObserver', () => {
    vi.stubGlobal('IntersectionObserver', undefined)
    const fait = vi.fn()
    quandVisible(document.createElement('div'), fait)
    expect(fait).toHaveBeenCalledOnce()
  })

  it('attend que l’élément approche de son conteneur, une seule fois', () => {
    let rappel: Rappel = () => {}
    let options: IntersectionObserverInit = {}
    const disconnect = vi.fn()
    vi.stubGlobal('IntersectionObserver', class {
      constructor(r: Rappel, o: IntersectionObserverInit) { rappel = r; options = o }
      observe() {}
      disconnect = disconnect
    })
    const page = document.createElement('div')
    page.className = 'page'
    const el = page.appendChild(document.createElement('span'))
    const fait = vi.fn()
    quandVisible(el, fait, '.page')
    expect(options.root).toBe(page)
    rappel([{ isIntersecting: false }])
    expect(fait).not.toHaveBeenCalled()
    rappel([{ isIntersecting: true }])
    expect(fait).toHaveBeenCalledOnce()
    expect(disconnect).toHaveBeenCalled()
  })
})
