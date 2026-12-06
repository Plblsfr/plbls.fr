import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest'
import { fermer, installerInfobulles } from './infobulle'

const ouvertes = new WeakSet<HTMLElement>()

beforeAll(() => {
  Object.assign(HTMLElement.prototype, {
    showPopover(this: HTMLElement) { ouvertes.add(this) },
    hidePopover(this: HTMLElement) { ouvertes.delete(this) },
  })
  const matches = Element.prototype.matches
  Element.prototype.matches = function (this: Element, selecteur: string) {
    if (selecteur === ':popover-open') return ouvertes.has(this as HTMLElement)
    if (selecteur === ':focus-visible') return true
    return matches.call(this, selecteur)
  } as typeof matches
  installerInfobulles()
})

afterEach(() => {
  fermer()
  document.body.innerHTML = ''
  vi.useRealTimers()
})

const survoler = (cible: Element) => cible.dispatchEvent(new MouseEvent('pointerover', { bubbles: true }))
const quitter = (cible: Element, vers: Element | null = null) => cible.dispatchEvent(new MouseEvent('pointerout', { bubbles: true, relatedTarget: vers }))
const bulle = () => document.getElementById('infobulle')

function bouton(titre = 'Paramètres') {
  document.body.innerHTML = `<button title="${titre}"><svg></svg></button><p>ailleurs</p>`
  return document.querySelector('button')!
}

describe('infobulles', () => {
  it('retire le title natif au survol et affiche la bulle après le délai', () => {
    vi.useFakeTimers()
    const b = bouton()
    survoler(b.querySelector('svg')!)
    expect(b.hasAttribute('title')).toBe(false)
    expect(b.getAttribute('data-infobulle')).toBe('Paramètres')
    expect(bulle()?.classList.contains('est-ouverte')).toBeFalsy()
    vi.advanceTimersByTime(500)
    expect(bulle()?.textContent).toBe('Paramètres')
    expect(bulle()?.classList.contains('est-ouverte')).toBe(true)
    expect(b.getAttribute('aria-describedby')).toBe('infobulle')
  })

  it('rend le title en quittant l’élément', () => {
    vi.useFakeTimers()
    const b = bouton()
    survoler(b)
    vi.advanceTimersByTime(500)
    quitter(b, document.querySelector('p'))
    expect(b.getAttribute('title')).toBe('Paramètres')
    expect(b.hasAttribute('data-infobulle')).toBe(false)
    expect(b.hasAttribute('aria-describedby')).toBe(false)
    expect(bulle()?.classList.contains('est-ouverte')).toBe(false)
  })

  it('ne ferme pas en passant d’un enfant à l’autre', () => {
    vi.useFakeTimers()
    const b = bouton()
    survoler(b)
    vi.advanceTimersByTime(500)
    quitter(b, b.querySelector('svg'))
    expect(bulle()?.classList.contains('est-ouverte')).toBe(true)
  })

  it('masque au clic sans rendre le title tant que le pointeur reste dessus', () => {
    vi.useFakeTimers()
    const b = bouton()
    survoler(b)
    vi.advanceTimersByTime(500)
    b.dispatchEvent(new MouseEvent('pointerdown', { bubbles: true }))
    expect(bulle()?.classList.contains('est-ouverte')).toBe(false)
    expect(b.hasAttribute('title')).toBe(false)
  })

  it('suit un title modifié pendant le survol', async () => {
    vi.useFakeTimers()
    const b = bouton()
    survoler(b)
    vi.advanceTimersByTime(500)
    b.setAttribute('title', 'Couper le micro')
    await Promise.resolve()
    expect(b.hasAttribute('title')).toBe(false)
    expect(bulle()?.textContent).toBe('Couper le micro')
    quitter(b)
    expect(b.getAttribute('title')).toBe('Couper le micro')
  })

  it('laisse le title des éléments personnalisés, qui s’en servent comme donnée', () => {
    document.body.innerHTML = '<plbls-modal title="Ancien Film (1999)"><button>OK</button></plbls-modal>'
    survoler(document.querySelector('button')!)
    expect(document.querySelector('plbls-modal')?.getAttribute('title')).toBe('Ancien Film (1999)')
  })

  it('ignore le toucher', () => {
    const b = bouton()
    const e = new MouseEvent('pointerover', { bubbles: true })
    Object.defineProperty(e, 'pointerType', { value: 'touch' })
    b.dispatchEvent(e)
    expect(b.getAttribute('title')).toBe('Paramètres')
  })

  it('s’affiche au focus clavier sans retirer le title', () => {
    vi.useFakeTimers()
    const b = bouton()
    b.focus()
    vi.advanceTimersByTime(500)
    expect(b.getAttribute('title')).toBe('Paramètres')
    expect(bulle()?.classList.contains('est-ouverte')).toBe(true)
    b.blur()
    expect(bulle()?.classList.contains('est-ouverte')).toBe(false)
  })
})
