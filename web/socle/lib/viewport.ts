export function startViewport(): void {
  const vv = window.visualViewport
  if (!vv) return
  const racine = document.documentElement.style
  const sync = () => {
    if (window.scrollY || window.scrollX) window.scrollTo(0, 0)
    racine.setProperty('--vvh', `${vv.height}px`)
    racine.setProperty('--vvt', `${Math.max(0, vv.offsetTop)}px`)
  }
  vv.addEventListener('resize', sync)
  vv.addEventListener('scroll', sync)
  window.addEventListener('scroll', sync, { passive: true })
  sync()
}
