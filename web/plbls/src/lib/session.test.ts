import { describe, expect, it } from 'vitest'
import { lieuOuvert, sessionOuverte } from './session'

describe('session', () => {
  it('ne dit où l’on est que dans l’app elle-même', () => {
    expect(lieuOuvert('ready', 'stats')).toBe('stats')
    expect(lieuOuvert('sections', 'films')).toBe('films')
    expect(lieuOuvert('activate', 'home')).toBe('')
    expect(lieuOuvert('denied', 'home')).toBe('')
  })
  it('est ouverte dès que la personne est connue', () => {
    for (const p of ['ready', 'panne', 'sections', 'activate', 'denied'] as const) expect(sessionOuverte(p)).toBe(true)
    for (const p of ['loading', 'login'] as const) expect(sessionOuverte(p)).toBe(false)
  })
})
