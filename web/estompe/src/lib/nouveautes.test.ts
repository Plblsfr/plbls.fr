import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { ChangelogEntry } from './types'

const { api } = vi.hoisted(() => ({ api: { changelog: vi.fn(), changelogSeen: vi.fn() } }))
vi.mock('./api', () => ({ api }))

const { decouperLigne, lignes, nouveautes, parSujet, resumeNote, titreNote } = await import('./nouveautes.svelte')

const note = (id: string, version = '', title = ''): ChangelogEntry =>
  ({ id, version, title, intro: '', warning: '', highlights: [], new: ['x'], improvements: [], fixes: [], published_at: '2026-12-06T10:00:00Z', updated_at: '2026-12-06T10:00:00Z' })

describe('nouveautés', () => {
  beforeEach(() => {
    vi.clearAllMocks()
    api.changelogSeen.mockResolvedValue(undefined)
    nouveautes.ecartee = false
  })

  it('titre : le titre, sinon la version, sinon un libellé générique', () => {
    expect(titreNote(note('a', '1.2.0', 'Grande mise à jour'))).toBe('Grande mise à jour')
    expect(titreNote(note('a', '1.2.0'))).toBe('Estompe 1.2.0')
    expect(titreNote(note('a'))).toBe('Mise à jour')
  })

  it('une ligne par élément, lignes vides ignorées', () => {
    expect(lignes(' Un \n\n  Deux\n ')).toEqual(['Un', 'Deux'])
  })

  it('sujet en tête de ligne : séparé du texte, sinon ligne entière', () => {
    expect(decouperLigne('Entracte : un épisode est compté comme vu')).toEqual({ sujet: 'Entracte', texte: 'Un épisode est compté comme vu' })
    expect(decouperLigne('Voyages : la carte s\'affiche de nouveau.')).toEqual({ sujet: 'Voyages', texte: 'La carte s\'affiche de nouveau.' })
    expect(decouperLigne('Navigation au choix dans Paramètres › Apparence : Classique, Lanceur.')).toEqual({ sujet: '', texte: 'Navigation au choix dans Paramètres › Apparence : Classique, Lanceur.' })
    expect(decouperLigne('Les émojis sont les mêmes partout')).toEqual({ sujet: '', texte: 'Les émojis sont les mêmes partout' })
  })

  it('à la une : titre plus long accepté', () => {
    expect(decouperLigne('Une navigation à votre goût : choisissez-la', 80)).toEqual({ sujet: 'Une navigation à votre goût', texte: 'Choisissez-la' })
  })

  it('regroupe les lignes par sujet, Général en tête, dans l\'ordre des rubriques', () => {
    const g = parSujet({ new: ['Voyages : une nuit', 'Navigation au choix'], improvements: ['Entracte : vu au générique', 'voyages : hébergements'], fixes: ['Voyages : la carte'] })
    expect(g).toEqual([
      { sujet: 'Général', lignes: [{ rubrique: 'new', texte: 'Navigation au choix' }] },
      { sujet: 'Voyages', lignes: [{ rubrique: 'new', texte: 'Une nuit' }, { rubrique: 'improvements', texte: 'Hébergements' }, { rubrique: 'fixes', texte: 'La carte' }] },
      { sujet: 'Entracte', lignes: [{ rubrique: 'improvements', texte: 'Vu au générique' }] },
    ])
  })

  it('résumé : le titre, sinon l\'introduction, sinon les deux premiers éléments', () => {
    const vide = { version: '1.0.0', title: '', intro: '', highlights: [], new: [], improvements: [], fixes: [] }
    expect(resumeNote({ ...vide, title: 'Grande' })).toBe('Grande')
    expect(resumeNote({ ...vide, intro: 'Intro' })).toBe('Intro')
    expect(resumeNote({ ...vide, highlights: ['Télé : diffusez'], new: ['Voyages : une nuit', 'Autre'] })).toBe('Télé · Une nuit')
  })

  it('charge les notes, signale les non lues puis les marque vues en gardant leur surlignage', async () => {
    api.changelog.mockResolvedValue({ entries: [note('c'), note('b'), note('a')], unread: 2, seen_at: null })
    await nouveautes.load()
    expect(nouveautes.derniere?.id).toBe('c')
    expect([0, 1, 2].map((i) => nouveautes.estNouvelle(i))).toEqual([true, true, false])
    await nouveautes.marquerVues()
    expect(api.changelogSeen).toHaveBeenCalledOnce()
    expect(nouveautes.unread).toBe(0)
    expect(nouveautes.derniere).toBeUndefined()
    expect(nouveautes.ecartee).toBe(true)
    expect([0, 1, 2].map((i) => nouveautes.estNouvelle(i))).toEqual([true, true, false])
  })

  it('rien à marquer : aucun appel', async () => {
    api.changelog.mockResolvedValue({ entries: [note('a')], unread: 0, seen_at: '2026-12-06T11:00:00Z' })
    await nouveautes.load()
    await nouveautes.marquerVues()
    expect(api.changelogSeen).not.toHaveBeenCalled()
    expect(nouveautes.derniere).toBeUndefined()
  })

  it('une erreur de chargement garde la liste précédente', async () => {
    api.changelog.mockResolvedValue({ entries: [note('a')], unread: 1, seen_at: null })
    await nouveautes.load()
    api.changelog.mockRejectedValue(new Error('hors ligne'))
    await nouveautes.load()
    expect(nouveautes.entries.map((n) => n.id)).toEqual(['a'])
    expect(nouveautes.unread).toBe(1)
  })
})
