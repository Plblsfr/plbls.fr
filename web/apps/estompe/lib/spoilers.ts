export function spoilers(node: HTMLElement, _html: string) {
  const mark = () => node.querySelectorAll<HTMLElement>('.spoiler').forEach((s) => (s.tabIndex = 0))
  mark()
  const toggle = (e: Event) => (e.target as HTMLElement).closest('.spoiler')?.classList.toggle('revealed')
  const key = (e: KeyboardEvent) => { if (e.key === 'Enter' || e.key === ' ') toggle(e) }
  node.addEventListener('click', toggle)
  node.addEventListener('keydown', key)
  return { update: mark, destroy() { node.removeEventListener('click', toggle); node.removeEventListener('keydown', key) } }
}
