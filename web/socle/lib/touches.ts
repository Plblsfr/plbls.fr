export type Frappe = Pick<KeyboardEvent, 'code' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>

const NOMS: Record<string, string> = {
  Control: 'Ctrl', Shift: 'Maj', Super: 'Windows', ControlLeft: 'Ctrl gauche', ControlRight: 'Ctrl droite', ShiftLeft: 'Maj gauche', ShiftRight: 'Maj droite', AltLeft: 'Alt', AltRight: 'Alt Gr', MetaLeft: 'Windows', MetaRight: 'Windows',
  Escape: 'Échap', Space: 'Espace', Enter: 'Entrée', Backspace: 'Retour arrière', Delete: 'Suppr', Insert: 'Inser', Home: 'Début', End: 'Fin', PageUp: 'Page haut', PageDown: 'Page bas', CapsLock: 'Verr. maj', NumLock: 'Verr. num',
  ScrollLock: 'Arrêt défil.', PrintScreen: 'Impr. écran', ContextMenu: 'Menu', ArrowUp: '↑', ArrowDown: '↓', ArrowLeft: '←', ArrowRight: '→',
  Minus: '-', Equal: '=', BracketLeft: '[', BracketRight: ']', Semicolon: ';', Quote: '\'', Backquote: '`', Backslash: '\\', Comma: ',', Period: '.', Slash: '/', IntlBackslash: '<',
  NumpadAdd: 'Pavé +', NumpadSubtract: 'Pavé -', NumpadMultiply: 'Pavé *', NumpadDivide: 'Pavé /', NumpadDecimal: 'Pavé .', NumpadEnter: 'Pavé Entrée',
}

export function combinaison(e: Frappe): string {
  if (/^(Control|Alt|Shift|Meta|OS)(Left|Right)$/.test(e.code)) return ''
  return [e.ctrlKey && 'Control', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Super', e.code].filter(Boolean).join('+')
}

export const touchesLisibles = (raccourci: string) => raccourci.split('+').map((t) => NOMS[t] ?? t.replace(/^(Key|Digit)/, '').replace(/^Numpad/, 'Pavé ')).join(' + ')

export const toucheSeule = (raccourci: string) => !/(^|\+)(Control|Alt|Shift)\+|(^|\+)F\d+$/.test(raccourci)

export const renonce = (e: Frappe) => e.code === 'Escape' && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey
