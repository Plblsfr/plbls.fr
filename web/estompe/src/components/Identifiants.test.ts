import { fireEvent, render } from '@testing-library/svelte'
import { afterEach, expect, it, vi } from 'vitest'
import Identifiants from './Identifiants.svelte'

type Appel = { methode: string; chemin: string; corps: Record<string, unknown> | undefined }

function serveur(reponses: Record<string, [number, unknown]>, compte = { email: 'lea@exemple.fr', email_editable: true, otp: false }) {
  const appels: Appel[] = []
  vi.stubGlobal('fetch', vi.fn(async (url: string, init: RequestInit) => {
    const chemin = new URL(url).pathname.replace(/^.*\/auth\/account/, '')
    appels.push({ methode: init.method!, chemin, corps: init.body ? JSON.parse(String(init.body)) : undefined })
    const [status, corps] = chemin ? reponses[chemin] : [200, compte]
    return new Response(status === 204 ? null : JSON.stringify(corps), { status, headers: { 'Content-Type': 'application/json' } })
  }))
  return appels
}
const saisir = (champ: HTMLElement, value: string) => fireEvent.input(champ, { target: { value } })

afterEach(() => vi.unstubAllGlobals())

it('change le mot de passe et montre le refus du serveur', async () => {
  const reponses: Record<string, [number, unknown]> = { '/password': [403, { error: 'wrong_password', message: 'Le mot de passe actuel est incorrect.' }] }
  const appels = serveur(reponses)
  const v = render(Identifiants, { nom: 'lea' })
  await fireEvent.click(await v.findByRole('button', { name: 'Changer mon mot de passe' }))
  await saisir(v.getByLabelText('Mot de passe actuel'), 'ancien')
  await saisir(v.getByLabelText('Nouveau mot de passe'), 'nouveau-mdp')
  const form = v.getByLabelText('Nouveau mot de passe').closest('form')!
  await fireEvent.submit(form)
  await v.findByText('Le mot de passe actuel est incorrect.')
  reponses['/password'] = [429, { error: 'too_many_attempts', message: 'Trop d’essais. Réessaie dans un quart d’heure.' }]
  await fireEvent.submit(form)
  await v.findByText('Trop d’essais. Réessaie dans un quart d’heure.')
  reponses['/password'] = [200, { other_sessions_closed: true }]
  await fireEvent.submit(form)
  await vi.waitFor(() => expect(v.queryByLabelText('Nouveau mot de passe')).toBeNull())
  expect(appels.at(-1)).toEqual({ methode: 'POST', chemin: '/password', corps: { current_password: 'ancien', new_password: 'nouveau-mdp', otp: '' } })
})

it('change l’adresse seulement après le code', async () => {
  const appels = serveur({ '/email': [204, null], '/email/confirm': [200, { email: 'neuve@exemple.fr' }] })
  const v = render(Identifiants, { nom: 'lea' })
  await fireEvent.click(await v.findByRole('button', { name: 'Changer mon adresse e-mail' }))
  await saisir(v.getByLabelText('Nouvelle adresse e-mail'), 'neuve@exemple.fr')
  await saisir(v.getByLabelText('Mot de passe actuel'), 'ancien')
  await fireEvent.submit(v.getByLabelText('Nouvelle adresse e-mail').closest('form')!)
  const code = await v.findByLabelText('Code reçu par e-mail')
  expect(v.getByText('Adresse e-mail : lea@exemple.fr')).toBeTruthy()
  await saisir(code, '123456')
  await fireEvent.submit(code.closest('form')!)
  await v.findByText('Adresse e-mail : neuve@exemple.fr')
  expect(appels.at(-1)!.corps).toEqual({ code: '123456' })
})

it('sans envoi d’e-mail, l’adresse ne se change pas ; avec la double authentification, le code est demandé', async () => {
  serveur({}, { email: 'lea@exemple.fr', email_editable: false, otp: true })
  const v = render(Identifiants, { nom: 'lea' })
  await fireEvent.click(await v.findByRole('button', { name: 'Changer mon mot de passe' }))
  expect(v.queryByRole('button', { name: 'Changer mon adresse e-mail' })).toBeNull()
  expect(v.getByLabelText('Code de double authentification')).toBeTruthy()
})
