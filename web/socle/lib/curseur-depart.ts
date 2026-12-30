export const curseurAuDepart = (n: HTMLElement) => {
  if (typeof matchMedia === 'function' && !matchMedia('(pointer: coarse)').matches) n.focus({ preventScroll: true })
}
