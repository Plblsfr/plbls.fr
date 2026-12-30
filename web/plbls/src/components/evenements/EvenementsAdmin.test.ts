import { confirmation } from '@plbls/ui-svelte'
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { api } from '../../../../apps/estompe/lib/api'
import type { EvenementAdmin, EvenementSaisie } from '../../../../socle/lib/evenement'
import { router } from '../../../../socle/lib/route.svelte'
import { evenements } from '../../../../apps/estompe/lib/evenement.svelte'
import Entete from '../../../../socle/components/Entete.svelte'
import EvenementsAdmin from './EvenementsAdmin.svelte'

const noel: EvenementAdmin = { id: 'e1', decor: 'noel', name: 'Noël 2026', starts_on: '2026-12-01', ends_on: '2027-01-06', active: false, subtitle: '', message: '', updated_at: '2026-12-01T10:00:00Z' }

let liste: EvenementAdmin[]

beforeEach(() => {
  liste = [noel]
  evenements.actualiserJour(new Date(2026, 11, 7, 12))
  vi.spyOn(api, 'adminEvenements').mockImplementation(async () => liste)
  vi.spyOn(api, 'createEvenement').mockImplementation(async (s: EvenementSaisie) => {
    const e = { ...s, id: 'e2', updated_at: '' }
    liste = [e, ...liste]
    return e
  })
  vi.spyOn(api, 'updateEvenement').mockImplementation(async (id: string, s: EvenementSaisie) => {
    const e = { ...s, id, updated_at: '' }
    liste = liste.map((x) => (x.id === id ? e : x))
    return e
  })
  vi.spyOn(api, 'deleteEvenement').mockImplementation(async (id: string) => { liste = liste.filter((x) => x.id !== id) })
})
afterEach(() => { confirmation.en?.resoudre({ ok: false, valeur: '' }); vi.restoreAllMocks(); router.remplacer('#/'); localStorage.clear() })

const ouvrir = async () => {
  render(Entete)
  render(EvenementsAdmin)
  return screen.findByRole('button', { name: /Noël 2026/ })
}

describe('administration des évènements', () => {
  it('active le décor de Noël livré désactivé, avec surtitre automatique dans l’aperçu', async () => {
    const ligne = await ouvrir()
    expect(ligne.textContent).toContain('désactivé')
    expect(ligne.textContent).toContain('du 1er décembre 2026 au 6 janvier 2027')
    await fireEvent.click(ligne)
    const apercu = screen.getByRole('complementary', { name: 'Aperçu' })
    expect(apercu.textContent).toContain('J-18 · nuit de Noël')
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Activer le décor pendant ces dates' }))
    await fireEvent.input(screen.getByLabelText('Message'), { target: { value: ' Joyeuses fêtes ' } })
    expect(apercu.textContent).toContain('Joyeuses fêtes')
    await fireEvent.click(screen.getByRole('button', { name: 'Enregistrer' }))
    await screen.findByText(/« Noël 2026 » enregistré, décor visible/)
    expect(api.updateEvenement).toHaveBeenCalledWith('e1', { decor: 'noel', name: 'Noël 2026', starts_on: '2026-12-01', ends_on: '2027-01-06', active: true, subtitle: '', message: 'Joyeuses fêtes' })
    expect((await screen.findByRole('button', { name: /Noël 2026/ })).textContent).toContain('en cours')
  })

  it('propose un nouvel évènement de Noël et bloque un nom vide', async () => {
    await ouvrir()
    await fireEvent.click(screen.getByRole('button', { name: /Créer un évènement/ }))
    const nom = screen.getByLabelText('Nom') as HTMLInputElement
    expect(nom.value).toBe('Noël 2026')
    await fireEvent.input(nom, { target: { value: ' ' } })
    expect(screen.getByText('Nom requis')).toBeTruthy()
    expect((screen.getByRole('button', { name: 'Enregistrer' }) as HTMLButtonElement).disabled).toBe(true)
    await fireEvent.input(nom, { target: { value: 'Fêtes' } })
    await fireEvent.input(screen.getByLabelText('Surtitre de la page de connexion'), { target: { value: 'Bientôt les fêtes' } })
    expect(screen.getByRole('complementary', { name: 'Aperçu' }).textContent).toContain('Bientôt les fêtes')
    await fireEvent.click(screen.getByRole('button', { name: 'Enregistrer' }))
    await waitFor(() => expect(api.createEvenement).toHaveBeenCalledWith({ decor: 'noel', name: 'Fêtes', starts_on: '2026-12-01', ends_on: '2027-01-06', active: true, subtitle: 'Bientôt les fêtes', message: '' }))
  })

  it('change de thème : dates proposées, aperçu et accessoire du thème choisi', async () => {
    await ouvrir()
    await fireEvent.click(screen.getByRole('button', { name: /Créer un évènement/ }))
    await fireEvent.click(within(screen.getByRole('radiogroup', { name: 'Décor' })).getByRole('radio', { name: 'Halloween' }))
    expect((screen.getByLabelText('Nom') as HTMLInputElement).value).toBe('Halloween 2027')
    const apercu = screen.getByRole('complementary', { name: 'Aperçu' })
    expect(apercu.textContent).toContain('31 octobre · Halloween')
    expect(apercu.textContent).toContain('Plbls, sur invitation seulement.')
    expect(apercu.textContent).toContain('chute légère de feuilles mortes')
    expect(apercu.querySelector('.accessoire.halloween')).not.toBeNull()
    await fireEvent.click(screen.getByRole('button', { name: 'Enregistrer' }))
    await waitFor(() => expect(api.createEvenement).toHaveBeenCalledWith({ decor: 'halloween', name: 'Halloween 2027', starts_on: '2027-10-24', ends_on: '2027-11-01', active: true, subtitle: '', message: '' }))
  })

  it('supprime après confirmation', async () => {
    await fireEvent.click(await ouvrir())
    await fireEvent.click(screen.getByRole('button', { name: 'Supprimer' }))
    await waitFor(() => expect(confirmation.en).toBeTruthy())
    confirmation.en!.resoudre({ ok: true, valeur: '' })
    await screen.findByText('« Noël 2026 » supprimé')
    expect(api.deleteEvenement).toHaveBeenCalledWith('e1')
    expect(await screen.findByText('Aucun évènement.')).toBeTruthy()
  })
})
