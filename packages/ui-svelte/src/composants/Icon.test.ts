import { render } from '@testing-library/svelte'
import { describe, expect, it } from 'vitest'
import Icon, { cleIcone, type IconName, NOMS_ICONES, traceIcone } from './Icon.svelte'

const sources = import.meta.glob<string>(['../**/*.svelte', '../../vitrine/**/*.svelte'], { query: '?raw', import: 'default', eager: true })

describe('Icon', () => {
  it('trace chaque nom écrit en dur dans la bibliothèque', () => {
    for (const src of Object.values(sources)) {
      for (const m of src.matchAll(/<Icon [^>]*?name="([^"]+)"/g)) expect(traceIcone(m[1] as IconName), m[1]).toMatch(/^<(path|circle|rect)/)
    }
  })

  it('trace chaque nom du jeu', () => {
    for (const n of NOMS_ICONES) expect(traceIcone(n), n).toMatch(/^<(path|circle|rect|g)/)
  })

  it('renvoie les anciens noms vers le jeu v3', () => {
    expect(cleIcone('search')).toBe('cherche')
    expect(traceIcone('pin')).toBe(traceIcone('epingle'))
  })

  it('remplit les icônes pleines et trace les autres au trait de 1,8', () => {
    const plein = render(Icon, { name: 'play' }).container.querySelector('svg')!
    expect(plein.getAttribute('fill')).toBe('currentColor')
    const trait = render(Icon, { name: 'hash' }).container.querySelector('svg')!
    expect(trait.getAttribute('stroke-width')).toBe('1.8')
  })
})
