import { describe, expect, it } from 'vitest'
import { combinaison, renonce, toucheSeule, touchesLisibles } from './touches'

const frappe = (p: Partial<KeyboardEvent>) => ({ code: 'KeyO', ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...p })

describe('raccourcis clavier', () => {
  it('écrit une combinaison, et attend la vraie touche après un modificateur', () => {
    expect(combinaison(frappe({ ctrlKey: true, shiftKey: true }))).toBe('Control+Shift+KeyO')
    expect(combinaison(frappe({ code: 'ShiftLeft', shiftKey: true }))).toBe('')
  })
  it('se lit en français', () => {
    expect(['Alt+F10', 'Control+Shift+KeyO', 'Digit5', 'Escape', 'Super+Space', 'Numpad4', 'PageUp'].map(touchesLisibles)).toEqual(['Alt + F10', 'Ctrl + Maj + O', '5', 'Échap', 'Windows + Espace', 'Pavé 4', 'Page haut'])
  })
  it('reconnaît une touche qui bloquerait les autres logiciels', () => {
    for (const seule of ['KeyA', 'Escape', 'Space', 'Super+KeyA', 'Insert']) expect(toucheSeule(seule), seule).toBe(true)
    for (const bonne of ['F10', 'Alt+F10', 'Control+KeyA', 'Shift+Digit1', 'Super+Shift+KeyA', 'F24']) expect(toucheSeule(bonne), bonne).toBe(false)
  })
  it('renonce avec Échap seul', () => {
    expect(renonce(frappe({ code: 'Escape' }))).toBe(true)
    expect(renonce(frappe({ code: 'Escape', ctrlKey: true }))).toBe(false)
  })
})
