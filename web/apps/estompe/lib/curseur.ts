const COPIES = ['boxSizing', 'width', 'paddingTop', 'paddingRight', 'paddingBottom', 'paddingLeft', 'borderTopWidth', 'borderRightWidth', 'borderBottomWidth', 'borderLeftWidth', 'borderStyle', 'fontFamily', 'fontSize', 'fontWeight', 'fontStyle', 'fontVariant', 'fontStretch', 'lineHeight', 'letterSpacing', 'wordSpacing', 'textIndent', 'textTransform', 'tabSize'] as const

/** Position (px, depuis le bord gauche de la zone de saisie) du caractère d'indice `index`, mesurée sur une copie invisible. */
export function positionCaractere(ta: HTMLTextAreaElement, index: number): number {
  const style = getComputedStyle(ta)
  const copie = document.createElement('div')
  for (const p of COPIES) copie.style[p] = style[p]
  Object.assign(copie.style, { position: 'absolute', visibility: 'hidden', top: '0', left: '-9999px', whiteSpace: 'pre-wrap', overflowWrap: 'break-word', overflow: 'hidden' })
  copie.textContent = ta.value.slice(0, index)
  const repere = document.createElement('span')
  repere.textContent = ta.value.slice(index) || '.'
  copie.appendChild(repere)
  document.body.appendChild(copie)
  const x = repere.offsetLeft - ta.scrollLeft
  copie.remove()
  return x
}
