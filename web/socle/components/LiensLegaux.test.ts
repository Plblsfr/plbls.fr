import { render } from '@testing-library/svelte'
import { expect, it } from 'vitest'
import LiensLegaux from './LiensLegaux.svelte'

const pages = Object.keys(import.meta.glob('../../plbls/public/*.html', { query: '?raw' })).map((f) => f.split('/').pop())

it('ouvre des pages légales qui existent dans public/', () => {
  const liens = render(LiensLegaux).getAllByRole('link') as HTMLAnchorElement[]
  expect(liens.map((a) => a.textContent)).toEqual(['Conditions', 'Confidentialité', 'Mentions légales'])
  for (const a of liens) expect(pages).toContain(new URL(a.href).pathname.slice(1))
})
