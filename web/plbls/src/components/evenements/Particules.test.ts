import { render } from '@testing-library/svelte'
import { flushSync } from 'svelte'
import { beforeEach, describe, expect, it } from 'vitest'
import type { Evenement } from '../../../../socle/lib/evenement'
import { evenements } from '../../../../apps/estompe/lib/evenement.svelte'
import { prefs } from '../../../../socle/lib/prefs.svelte'
import Accessoire from './Accessoire.svelte'
import Particules from './Particules.svelte'

const noel: Evenement = { id: 'n', decor: 'noel', name: 'Noël', starts_on: '2026-12-01', ends_on: '2027-01-06', subtitle: '', message: '' }

beforeEach(() => {
  prefs.decorsEteints = []
  evenements.remplacer([])
  evenements.actualiserJour(new Date(2026, 11, 7, 12))
})

describe('particules et accessoire du thème', () => {
  it('ne tombent que pendant un évènement, décor allumé', () => {
    const { container } = render(Particules, { nombre: 5 })
    expect(container.querySelector('.particules')).toBeNull()
    evenements.remplacer([noel])
    flushSync()
    expect(container.querySelectorAll('.particules i')).toHaveLength(5)
    expect(container.querySelector('.particules')?.getAttribute('data-forme')).toBe('rond')
    evenements.basculer()
    flushSync()
    expect(container.querySelector('.particules')).toBeNull()
  })

  it('suivent la recette du thème actif', () => {
    evenements.remplacer([{ ...noel, decor: 'halloween' }])
    const p = render(Particules)
    expect(p.container.querySelectorAll('.particules i svg')).toHaveLength(14)
    expect(p.container.querySelector('.particules')?.getAttribute('data-forme')).toBe('feuille')
    expect(render(Accessoire).container.querySelector('.accessoire.halloween')).not.toBeNull()
  })

  it('prennent le décor imposé par l’aperçu, même sans évènement', () => {
    expect(render(Particules, { decor: 'valentin', nombre: 3 }).container.querySelectorAll('[data-forme="coeur"] i')).toHaveLength(3)
    expect(render(Accessoire, { decor: 'paques' }).container.querySelector('.accessoire.paques')).not.toBeNull()
    expect(render(Accessoire).container.querySelector('.accessoire')).toBeNull()
  })
})
