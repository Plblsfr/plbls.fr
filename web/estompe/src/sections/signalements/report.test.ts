import { describe, expect, it } from 'vitest'
import { loadDraft, saveDraft } from './report'

describe('brouillon de signalement', () => {
  it('se conserve puis se vide', () => {
    expect(loadDraft()).toEqual({ title: '', description: '', category: '' })
    saveDraft({ title: 'Le vocal coupe', description: 'après 5 min', category: 'vocal' })
    expect(loadDraft().title).toBe('Le vocal coupe')
    saveDraft({ title: '', description: '', category: '' })
    expect(loadDraft().description).toBe('')
  })
})
