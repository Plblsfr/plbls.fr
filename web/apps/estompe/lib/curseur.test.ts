import { afterEach, describe, expect, it, vi } from 'vitest'
import { positionCaractere } from './curseur'

afterEach(() => vi.restoreAllMocks())

describe('positionCaractere', () => {
  it('mesure le texte qui précède l\'indice et retire la copie', () => {
    const ta = document.createElement('textarea')
    ta.value = 'bonjour :thi'
    document.body.appendChild(ta)
    let mesure = ''
    vi.spyOn(HTMLElement.prototype, 'offsetLeft', 'get').mockImplementation(function (this: HTMLElement) { mesure = this.parentElement?.firstChild?.textContent ?? ''; return 64 })
    expect(positionCaractere(ta, 8)).toBe(64)
    expect(mesure).toBe('bonjour ')
    expect(document.body.children.length).toBe(1)
    ta.remove()
  })
})
