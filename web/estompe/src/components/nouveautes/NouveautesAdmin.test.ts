import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { api } from '../../lib/api'
import { confirmation } from '../../lib/confirm.svelte'
import type { ChangelogEntry, ChangelogInput } from '../../lib/types'
import NouveautesAdmin from './NouveautesAdmin.svelte'

const publiee: ChangelogEntry = {
  id: 'n1', version: '0.150.0', title: '', intro: '', warning: '', highlights: [], new: ['Ancienne'], improvements: [], fixes: [],
  published_at: '2026-12-01T10:00:00Z', updated_at: '2026-12-01T10:00:00Z',
}

let notes: ChangelogEntry[]

beforeEach(() => {
  notes = [publiee]
  vi.spyOn(api, 'adminChangelog').mockImplementation(async () => notes)
  vi.spyOn(api, 'createChangelog').mockImplementation(async (c: ChangelogInput) => {
    const n = { ...c, id: 'n2', published_at: c.published ? '2026-12-06T10:00:00Z' : null, updated_at: '2026-12-06T10:00:00Z' }
    notes = [n, ...notes]
    return n
  })
  vi.spyOn(api, 'updateChangelog').mockImplementation(async (id: string, c: ChangelogInput) => {
    const n = { ...c, id, published_at: c.published ? '2026-12-06T11:00:00Z' : null, updated_at: '2026-12-06T11:00:00Z' }
    notes = notes.map((x) => (x.id === id ? n : x))
    return n
  })
})
afterEach(() => { confirmation.en?.resoudre({ ok: false, valeur: '' }); vi.restoreAllMocks() })

const texte = (n: number) => screen.getByLabelText(`Texte de la ligne ${n}`) as HTMLInputElement
const tuiles = () => [...screen.getByRole('complementary', { name: 'Aperçu' }).querySelectorAll('.nv-tuile')].map((t) => [t.querySelector('h5')?.textContent, [...t.querySelectorAll('li')].map((l) => l.textContent)])

async function nouvelle() {
  render(NouveautesAdmin, { fail: (e: unknown) => { throw e } })
  await screen.findByText('Estompe 0.150.0')
  await fireEvent.click(screen.getByRole('button', { name: /Nouvelle note/ }))
}

describe('administration des notes de version', () => {
  it('rédige ligne par ligne avec aperçu, enregistre le brouillon puis le publie après confirmation', async () => {
    await nouvelle()
    await fireEvent.input(screen.getByLabelText('Version'), { target: { value: '0.160.0' } })
    await fireEvent.input(texte(1), { target: { value: 'Une' } })
    await fireEvent.keyDown(texte(1), { key: 'Enter' })
    await waitFor(() => expect(document.activeElement).toBe(texte(2)))
    await fireEvent.input(texte(2), { target: { value: 'Deux' } })
    await fireEvent.click(screen.getByRole('button', { name: /Ajouter une ligne/ }))
    await fireEvent.click(within(screen.getByRole('radiogroup', { name: 'Type de la ligne 3' })).getByRole('radio', { name: 'Corrigé' }))
    await fireEvent.input(screen.getByLabelText('Sujet de la ligne 3'), { target: { value: 'Voyages' } })
    await fireEvent.input(texte(3), { target: { value: 'la carte' } })

    expect(screen.getByRole('complementary', { name: 'Aperçu' }).textContent).toContain('Estompe 0.160.0')
    expect(tuiles()).toEqual([['Général', ['NouveauUne', 'NouveauDeux']], ['Voyages', ['CorrigéLa carte']]])

    await fireEvent.click(screen.getByRole('button', { name: 'Enregistrer le brouillon' }))
    await screen.findByText('Brouillon enregistré')
    expect(api.createChangelog).toHaveBeenCalledWith({ version: '0.160.0', title: '', intro: '', warning: '', highlights: [], new: ['Une', 'Deux'], improvements: [], fixes: ['Voyages : la carte'], published: false })

    await fireEvent.click(screen.getByRole('button', { name: /Publier/ }))
    await waitFor(() => expect(confirmation.en?.titre).toBe('Publier la note'))
    confirmation.en?.resoudre({ ok: true, valeur: '' })
    await screen.findByText('Note publiée')
    expect(api.updateChangelog).toHaveBeenCalledWith('n2', expect.objectContaining({ published: true }))
    expect(screen.getByRole('button', { name: 'Repasser en brouillon' })).toBeTruthy()
  })

  it('refuse d’enregistrer une note sans contenu', async () => {
    await nouvelle()
    expect((screen.getByRole('button', { name: 'Enregistrer le brouillon' }) as HTMLButtonElement).disabled).toBe(true)
  })

  it('met une ligne à la une et signale le jargon', async () => {
    await nouvelle()
    await fireEvent.input(texte(1), { target: { value: 'Correction du bug de la carte' } })
    expect(screen.getByText('Jargon : « bug »')).toBeTruthy()
    expect(screen.getByText('• 1 ligne à reformuler')).toBeTruthy()
    await fireEvent.input(texte(1), { target: { value: 'Entracte sur la télé' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Mettre la ligne 1 à la une' }))
    expect((screen.getByLabelText("Titre de l'élément à la une 1") as HTMLInputElement).value).toBe('Entracte sur la télé')
    expect(texte(1).value).toBe('')
    await fireEvent.input(screen.getByLabelText("Description de l'élément à la une 1"), { target: { value: 'depuis Android' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Enregistrer le brouillon' }))
    await screen.findByText('Brouillon enregistré')
    expect(api.createChangelog).toHaveBeenCalledWith(expect.objectContaining({ highlights: ['Entracte sur la télé : depuis Android'], new: [] }))
  })

  it('importe un texte qui remplace le contenu, sans rien enregistrer', async () => {
    await nouvelle()
    await fireEvent.click(screen.getByRole('button', { name: 'Importer un texte' }))
    await fireEvent.input(screen.getByLabelText('Texte à importer'), { target: { value: '## Divers\n- x' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Remplacer le contenu' }))
    expect(screen.getByRole('alert').textContent).toContain('Rubrique inconnue : « Divers »')

    await fireEvent.input(screen.getByLabelText('Texte à importer'), { target: { value: '# Estompe 0.170.0\nAttention : relancez l\'app.\n## À la une\n- Télé : diffusez\n## Corrections\n- Vocal : le son revient' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Remplacer le contenu' }))
    await screen.findByText('Texte importé : relisez puis enregistrez.')
    expect(api.createChangelog).not.toHaveBeenCalled()
    expect((screen.getByLabelText('Version') as HTMLInputElement).value).toBe('0.170.0')
    expect((screen.getByLabelText('Sujet de la ligne 1') as HTMLInputElement).value).toBe('Vocal')
    expect(tuiles()).toEqual([['Vocal', ['CorrigéLe son revient']]])

    await fireEvent.click(screen.getByRole('button', { name: 'Enregistrer le brouillon' }))
    await screen.findByText('Brouillon enregistré')
    expect(api.createChangelog).toHaveBeenCalledWith({ version: '0.170.0', title: '', intro: '', warning: "relancez l'app.", highlights: ['Télé : diffusez'], new: [], improvements: [], fixes: ['Vocal : le son revient'], published: false })
  })
})
