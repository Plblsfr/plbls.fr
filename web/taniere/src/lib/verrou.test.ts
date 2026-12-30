import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { surveiller } from './verrou'

const MINUTE = 60_000
let arreter = () => {}
beforeEach(() => { vi.useFakeTimers(); localStorage.clear() })
afterEach(() => { arreter(); vi.useRealTimers() })

it('se verrouille une seule fois sans geste, et un geste repousse', () => {
  const fermer = vi.fn()
  arreter = surveiller(10, fermer)
  vi.advanceTimersByTime(9 * MINUTE)
  dispatchEvent(new Event('keydown'))
  vi.advanceTimersByTime(9 * MINUTE)
  expect(fermer).not.toHaveBeenCalled()
  vi.advanceTimersByTime(5 * MINUTE)
  expect(fermer).toHaveBeenCalledTimes(1)
})

it('un geste dans un autre onglet repousse aussi', () => {
  const fermer = vi.fn()
  arreter = surveiller(10, fermer)
  vi.advanceTimersByTime(9 * MINUTE)
  localStorage.setItem('taniere.activite', String(Date.now()))
  vi.advanceTimersByTime(5 * MINUTE)
  expect(fermer).not.toHaveBeenCalled()
})

it('au réveil de l’ordinateur, le premier geste verrouille au lieu de prolonger', () => {
  const fermer = vi.fn()
  arreter = surveiller(10, fermer)
  vi.setSystemTime(Date.now() + 60 * MINUTE)
  dispatchEvent(new Event('pointermove'))
  expect(fermer).toHaveBeenCalledTimes(1)
})
