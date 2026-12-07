import { fireEvent, render } from '@testing-library/svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import ChampDate from './ChampDate.svelte'

const jour = (iso: string) => document.querySelector<HTMLButtonElement>(`.cdate-jour[data-iso="${iso}"]`)!

describe('ChampDate', () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ['Date'] })
    vi.setSystemTime(new Date(2026, 11, 7, 18, 22))
  })
  afterEach(() => vi.useRealTimers())

  it('affiche la valeur en français et ouvre le calendrier sur le mois choisi', async () => {
    render(ChampDate, { value: '2026-11-03', type: 'date' })
    const champ = document.querySelector<HTMLButtonElement>('.cdate-champ')!
    expect(champ.textContent).toContain('mar. 3 nov. 2026')
    await fireEvent.click(champ)
    expect(document.querySelector('.cdate-mois')!.textContent).toBe('novembre 2026')
    expect(jour('2026-11-03').getAttribute('aria-pressed')).toBe('true')
    await vi.waitFor(() => expect(document.activeElement).toBe(jour('2026-11-03')))
  })

  it('choisit un jour, prévient le parent et se ferme', async () => {
    const onchange = vi.fn()
    render(ChampDate, { type: 'date', onchange })
    await fireEvent.click(document.querySelector('.cdate-champ')!)
    await fireEvent.click(jour('2026-12-24'))
    expect(onchange).toHaveBeenCalledWith('2026-12-24')
    expect(document.querySelector('.cdate-jours')).toBeNull()
  })

  it('se déplace au clavier et change de mois', async () => {
    render(ChampDate, { type: 'date' })
    await fireEvent.click(document.querySelector('.cdate-champ')!)
    await vi.waitFor(() => expect(document.activeElement).toBe(jour('2026-12-07')))
    await fireEvent.keyDown(jour('2026-12-07'), { key: 'ArrowDown' })
    await vi.waitFor(() => expect(document.activeElement).toBe(jour('2026-12-14')))
    await fireEvent.keyDown(jour('2026-12-14'), { key: 'PageDown' })
    await vi.waitFor(() => expect(document.activeElement).toBe(jour('2027-01-14')))
    expect(document.querySelector('.cdate-mois')!.textContent).toBe('janvier 2027')
  })

  it('compose date et heure, en prenant l’heure actuelle arrondie au pas', async () => {
    const onchange = vi.fn()
    render(ChampDate, { type: 'datetime-local', pas: 15, onchange })
    await fireEvent.click(document.querySelector('.cdate-champ')!)
    await fireEvent.click(jour('2026-12-10'))
    expect(onchange).toHaveBeenLastCalledWith('2026-12-10T18:30')
    expect(document.querySelector('.cdate-jours')).not.toBeNull()
    await fireEvent.click(document.querySelector('[aria-label="9 h"]')!)
    expect(onchange).toHaveBeenLastCalledWith('2026-12-10T09:30')
    await fireEvent.click(document.querySelector('[aria-label="45 min"]')!)
    expect(onchange).toHaveBeenLastCalledWith('2026-12-10T09:45')
  })

  it('refuse les jours hors des bornes', async () => {
    const onchange = vi.fn()
    render(ChampDate, { type: 'date', min: '2026-12-05', onchange })
    await fireEvent.click(document.querySelector('.cdate-champ')!)
    expect(jour('2026-12-04').disabled).toBe(true)
    await fireEvent.click(jour('2026-12-04'))
    expect(onchange).not.toHaveBeenCalled()
  })

  it('efface la valeur et ferme à Échap sans remonter au modal', async () => {
    const onchange = vi.fn()
    const parent = vi.fn()
    document.body.addEventListener('keydown', parent)
    render(ChampDate, { type: 'time', value: '07:30', onchange })
    const champ = document.querySelector<HTMLButtonElement>('.cdate-champ')!
    await fireEvent.click(champ)
    await fireEvent.keyDown(document.querySelector('.cdate-pop')!, { key: 'Escape' })
    expect(parent).not.toHaveBeenCalled()
    expect(document.querySelector('.cdate-col')).toBeNull()
    expect(document.activeElement).toBe(champ)
    await fireEvent.click(champ)
    await fireEvent.click(document.querySelector<HTMLButtonElement>('.cdate-pied .ghost')!)
    expect(onchange).toHaveBeenCalledWith('')
    document.body.removeEventListener('keydown', parent)
  })
})
