import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { ChangelogEntry } from './types'

const { api } = vi.hoisted(() => ({ api: { changelog: vi.fn(), changelogSeen: vi.fn() } }))
vi.mock('./api', () => ({ api, ApiError: class extends Error {} }))

const { alertesLigne, decouperLigne, depuisBrouillon, illustrationValide, imageIllustration, importerNote, lignes, nouveautes, parSujet, resumeNote, titreNote, versBrouillon } = await import('./nouveautes.svelte')

const PRESENTATION = { style: 'standard', big_number: '', illustration: '', welcome: [] } as const

const note = (id: string, version = '', title = ''): ChangelogEntry =>
  ({ id, version, title, intro: '', warning: '', highlights: [], new: ['x'], improvements: [], fixes: [], ...PRESENTATION, welcome: [], published_at: '2026-12-06T10:00:00Z', updated_at: '2026-12-06T10:00:00Z' })

describe('nouveautés', () => {
  beforeEach(() => {
    vi.clearAllMocks()
    api.changelogSeen.mockResolvedValue(undefined)
    localStorage.clear()
  })

  it('titre : le titre, sinon la version, sinon un libellé générique', () => {
    expect(titreNote(note('a', '1.2.0', 'Grande mise à jour'))).toBe('Grande mise à jour')
    expect(titreNote(note('a', '1.2.0'))).toBe('Plbls 1.2.0')
    expect(titreNote(note('a'))).toBe('Mise à jour')
  })

  it('une ligne par élément, lignes vides ignorées', () => {
    expect(lignes(' Un \n\n  Deux\n ')).toEqual(['Un', 'Deux'])
  })

  it('sujet en tête de ligne : séparé du texte, sinon ligne entière', () => {
    expect(decouperLigne('Entracte : un épisode est compté comme vu')).toEqual({ sujet: 'Entracte', texte: 'un épisode est compté comme vu' })
    expect(decouperLigne('Voyages : la carte s\'affiche de nouveau.')).toEqual({ sujet: 'Voyages', texte: 'la carte s\'affiche de nouveau.' })
    expect(decouperLigne('Navigation au choix dans Paramètres › Apparence : Classique, Lanceur.')).toEqual({ sujet: '', texte: 'Navigation au choix dans Paramètres › Apparence : Classique, Lanceur.' })
    expect(decouperLigne('Les émojis sont les mêmes partout')).toEqual({ sujet: '', texte: 'Les émojis sont les mêmes partout' })
  })

  it('à la une : titre plus long accepté', () => {
    expect(decouperLigne('Une navigation à votre goût : choisissez-la', 80)).toEqual({ sujet: 'Une navigation à votre goût', texte: 'choisissez-la' })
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

  it('éditeur : une note devient un brouillon ligne par ligne, et revient à l\'identique', () => {
    const n = { version: '1.0.0', title: 'T', intro: 'I', warning: 'W', highlights: ['Télé : diffusez', 'Seul'], new: ['Voyages : une nuit', 'Sans sujet'], improvements: [], fixes: ['Entracte : vu'], ...PRESENTATION, welcome: [] }
    const b = versBrouillon(n)
    expect(b.une.map(({ titre, texte }) => [titre, texte])).toEqual([['Télé', 'diffusez'], ['Seul', '']])
    expect(b.lignes.map(({ rubrique, sujet, texte }) => [rubrique, sujet, texte])).toEqual([['new', 'Voyages', 'une nuit'], ['new', '', 'Sans sujet'], ['fixes', 'Entracte', 'vu']])
    expect(depuisBrouillon(b)).toEqual(n)
  })

  it('éditeur : lignes vides ignorées, sujet « Général » retiré, une note vide garde une ligne à remplir', () => {
    const b = versBrouillon({ version: '1.0.0' })
    expect(b.lignes).toHaveLength(1)
    b.lignes.push({ id: 99, rubrique: 'improvements', sujet: ' général ', texte: ' Plus vite ' }, { id: 100, rubrique: 'fixes', sujet: 'Vocal', texte: '  ' })
    b.une.push({ id: 101, titre: '  ', texte: 'orpheline' })
    expect(depuisBrouillon(b)).toMatchObject({ highlights: [], new: [], improvements: ['Plus vite'], fixes: [] })
  })

  it('alertes de rédaction : jargon et longueur', () => {
    expect(alertesLigne('Correction du bug de la carte Leaflet')).toEqual(['Jargon : « bug », « leaflet »'])
    expect(alertesLigne('x'.repeat(141))).toEqual(['Trop long : 141 caractères (140 conseillés)'])
    expect(alertesLigne('La carte s\'affiche de nouveau.')).toEqual([])
  })

  it('import : texte structuré par titres', () => {
    const b = importerNote(`# Estompe 0.165.0 — Quoi de neuf
Une nouvelle navigation au choix,
et Entracte sur la télé.
Attention : les voyages repartent de zéro.

## À la une
- Une navigation à votre goût : Classique, Lanceur, Espaces ou Arbre.

## Nouveautés
- Voyages : ajoutez une nuit.
- [x] Profil : couleur de bannière.

## Améliorations
* Smileys en tête du sélecteur.

## Corrections
1. Voyages : la carte s'affiche de nouveau.`)
    expect(depuisBrouillon(b)).toEqual({
      version: '0.165.0', title: 'Quoi de neuf', intro: 'Une nouvelle navigation au choix, et Entracte sur la télé.', warning: 'les voyages repartent de zéro.',
      highlights: ['Une navigation à votre goût : Classique, Lanceur, Espaces ou Arbre.'], new: ['Voyages : ajoutez une nuit.', 'Profil : couleur de bannière.'],
      improvements: ['Smileys en tête du sélecteur.'], fixes: ['Voyages : la carte s\'affiche de nouveau.'], ...PRESENTATION, welcome: [],
    })
  })

  it('import : JSON de l\'API, et erreurs lisibles', () => {
    expect(depuisBrouillon(importerNote('{"version":"2.0.0","new":["Un"],"published":true}'))).toMatchObject({ version: '2.0.0', new: ['Un'] })
    expect(() => importerNote('{"new":"Un"}')).toThrow('« new » doit être une liste de textes')
    expect(() => importerNote('{nope')).toThrow('JSON illisible')
    expect(() => importerNote('## Divers\n- x')).toThrow('Rubrique inconnue : « Divers »')
    expect(() => importerNote('   ')).toThrow('Rien à importer')
    expect(() => importerNote('{"title":"T","welcome":"x"}')).toThrow("« welcome » doit être une liste d'étapes")
  })

  it('présentation majeure : grand chiffre, illustration et étapes de bienvenue aller-retour', () => {
    const n = { version: '1.0.0', title: 'T', intro: 'I', warning: '', highlights: [], new: ['Un'], improvements: [], fixes: [], style: 'majeure' as const, big_number: '1.0', illustration: '<svg/>', welcome: [{ title: 'Bienvenue', text: 'Texte' }] }
    const b = versBrouillon(n)
    expect([b.bienvenue, b.etapes.map((e) => e.titre)]).toEqual([true, ['Bienvenue']])
    expect(depuisBrouillon(b)).toEqual(n)
    b.etapes.push({ id: 99, titre: ' ', texte: '' })
    expect(depuisBrouillon(b).welcome).toEqual([{ title: 'Bienvenue', text: 'Texte' }])
    b.bienvenue = false
    b.style = 'standard'
    expect(depuisBrouillon(b)).toMatchObject({ style: 'standard', big_number: '', illustration: '', welcome: [] })
    expect(depuisBrouillon(importerNote('{"title":"T","new":["x"],"style":"majeure","big_number":"2.0","welcome":[{"title":"A","text":"B"}]}'))).toMatchObject({ style: 'majeure', big_number: '2.0', welcome: [{ title: 'A', text: 'B' }] })
  })

  it('illustration : SVG sans script, affichée comme image, dessin par défaut si vide', () => {
    expect(['', '<svg viewBox="0 0 1 1"/>'].map(illustrationValide)).toEqual([true, true])
    expect(['<img src=x>', '<svg><script>x</script></svg>', '<svg><foreignObject/></svg>'].map(illustrationValide)).toEqual([false, false, false])
    expect(imageIllustration('<svg/>')).toBe('data:image/svg+xml;charset=utf-8,%3Csvg%2F%3E')
    expect(decodeURIComponent(imageIllustration(''))).toContain('viewBox="0 0 420 230"')
  })

  it('écran de bienvenue : la note non lue la plus récente qui en a un, une seule fois', async () => {
    localStorage.clear()
    const etapes = [{ title: 'Bienvenue', text: '' }]
    api.changelog.mockResolvedValue({ entries: [note('c'), { ...note('b'), welcome: etapes }, { ...note('a'), welcome: etapes }], unread: 2, seen_at: null })
    await nouveautes.load()
    expect(nouveautes.bienvenue?.id).toBe('b')
    nouveautes.accueillir('b')
    expect(nouveautes.bienvenue).toBeUndefined()
    expect(JSON.parse(localStorage.getItem('plbls.bienvenue.vues') ?? '[]')).toEqual(['b'])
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
    expect(nouveautes.annonce).toBeUndefined()
    expect([0, 1, 2].map((i) => nouveautes.estNouvelle(i))).toEqual([true, true, false])
  })

  it('écarter l’annonce tient jusqu’à la note suivante', async () => {
    api.changelog.mockResolvedValue({ entries: [note('b'), note('a')], unread: 1, seen_at: null })
    await nouveautes.load()
    expect(nouveautes.annonce?.id).toBe('b')
    nouveautes.ecarter('b')
    await nouveautes.load()
    expect(nouveautes.annonce).toBeUndefined()
    expect(nouveautes.unread).toBe(1)
    api.changelog.mockResolvedValue({ entries: [note('c'), note('b'), note('a')], unread: 2, seen_at: null })
    await nouveautes.load()
    expect(nouveautes.annonce?.id).toBe('c')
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
