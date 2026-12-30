export function quandVisible(el: Element, fait: () => void, conteneur?: string, marge = '600px'): () => void {
  if (typeof IntersectionObserver !== 'function') { fait(); return () => {} }
  const o = new IntersectionObserver((entrees) => {
    if (entrees.some((e) => e.isIntersecting)) { o.disconnect(); fait() }
  }, { root: conteneur ? el.closest(conteneur) : null, rootMargin: marge })
  o.observe(el)
  return () => o.disconnect()
}
