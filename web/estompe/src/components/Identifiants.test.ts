import { fireEvent, render } from '@testing-library/svelte'
import { afterEach, expect, it, vi } from 'vitest'
import Identifiants from './Identifiants.svelte'

type Appel = { methode: string; chemin: string; corps: Record<string, unknown> | undefined }

function serveur(reponses: Record<string, [number, unknown]>, compte: unknown = { email: 'lea@exemple.fr', email_editable: true, otp: false, recent_login: false, recovery_codes: null, passkeys: null }) {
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
  serveur({}, { email: 'lea@exemple.fr', email_editable: false, otp: true, recent_login: false, recovery_codes: null, passkeys: null })
  const v = render(Identifiants, { nom: 'lea' })
  await fireEvent.click(await v.findByRole('button', { name: 'Changer mon mot de passe' }))
  expect(v.queryByRole('button', { name: 'Changer mon adresse e-mail' })).toBeNull()
  expect(v.getByLabelText('Code de double authentification')).toBeTruthy()
})

it('active la double authentification après un code, puis la retire', async () => {
  const appels = serveur({ '/otp': [200, { uri: 'otpauth://totp/plbls.fr:lea?secret=ABCDEFGH', secret: 'ABCDEFGH' }], '/otp/confirm': [200, { recovery_codes: ['AAAABBBBCCCC'] }], '/otp/remove': [204, null] })
  const v = render(Identifiants, { nom: 'lea' })
  await fireEvent.click(await v.findByRole('button', { name: 'Activer la double authentification' }))
  await saisir(v.getByLabelText('Mot de passe actuel'), 'ancien')
  await fireEvent.submit(v.getByLabelText('Mot de passe actuel').closest('form')!)
  const code = await v.findByLabelText('Code affiché par l’application')
  expect(v.getByRole('img', { name: /QR code/ })).toBeTruthy()
  expect(v.getByText('ABCD EFGH')).toBeTruthy()
  await saisir(code, '123456')
  await fireEvent.submit(code.closest('form')!)
  await v.findByText('AAAA-BBBB-CCCC')
  await fireEvent.click(v.getByRole('button', { name: 'C’est noté' }))
  expect(v.getByText('Codes de secours : 1')).toBeTruthy()
  await fireEvent.click(await v.findByRole('button', { name: 'Retirer la double authentification' }))
  await saisir(v.getByLabelText('Mot de passe actuel'), 'ancien')
  await saisir(v.getByLabelText('Code de double authentification'), '654321')
  await fireEvent.submit(v.getByLabelText('Mot de passe actuel').closest('form')!)
  await v.findByText('Double authentification : désactivée')
  expect(appels.at(-1)).toEqual({ methode: 'POST', chemin: '/otp/remove', corps: { current_password: 'ancien', otp: '654321' } })
})

it('ajoute une clé d’accès, montre l’annulation et signale une clé refusée', async () => {
  const signaler = vi.fn(async () => {})
  vi.stubGlobal('PublicKeyCredential', { parseCreationOptionsFromJSON: (o: unknown) => o, signalUnknownCredential: signaler })
  const creer = vi.fn(async (): Promise<unknown> => { throw new DOMException('', 'NotAllowedError') })
  Object.defineProperty(navigator, 'credentials', { configurable: true, value: { create: creer } })
  const compte = { email: 'lea@exemple.fr', email_editable: true, otp: false, recent_login: false, recovery_codes: null, passkeys: { rp_id: 'localhost', keys: [] as unknown[] } }
  const reponses: Record<string, [number, unknown]> = { '/passkey': [200, { rp: { id: 'localhost' } }], '/passkey/confirm': [409, { error: 'name_taken', message: 'Une de tes clés porte déjà ce nom.' }] }
  const appels = serveur(reponses, compte)
  const v = render(Identifiants, { nom: 'lea' })
  await fireEvent.click(await v.findByRole('button', { name: 'Ajouter une clé d’accès' }))
  await saisir(v.getByLabelText('Nom de la clé'), 'Téléphone')
  await saisir(v.getByLabelText('Mot de passe actuel'), 'ancien')
  const form = v.getByLabelText('Nom de la clé').closest('form')!
  await fireEvent.submit(form)
  await v.findByText('L’ajout a été annulé. Tu peux réessayer.')
  creer.mockResolvedValue({ id: 'abc', toJSON: () => ({ response: { clientDataJSON: 'c', attestationObject: 'a' } }) })
  await fireEvent.submit(form)
  await v.findByText('Une de tes clés porte déjà ce nom.')
  expect(signaler).toHaveBeenCalledWith({ rpId: 'localhost', credentialId: 'abc' })
  reponses['/passkey/confirm'] = [204, null]
  compte.passkeys.keys = [{ id: '1', credential_id: 'abc', name: 'Téléphone', created_at: 0 }]
  await fireEvent.submit(form)
  await v.findByRole('button', { name: 'Retirer la clé d’accès Téléphone' })
  expect(appels.at(-2)!.corps).toEqual({ name: 'Téléphone', client_data: 'c', attestation_object: 'a' })
})

it('hors du site, les clés d’accès se retirent mais ne s’ajoutent pas', async () => {
  vi.stubGlobal('PublicKeyCredential', { parseCreationOptionsFromJSON: () => ({}) })
  serveur({}, { email: 'lea@exemple.fr', email_editable: true, otp: false, recent_login: false, recovery_codes: null, passkeys: { rp_id: 'plbls.fr', keys: [{ id: '1', credential_id: 'abc', name: 'Mac', created_at: null }] } })
  const v = render(Identifiants, { nom: 'lea' })
  await v.findByRole('button', { name: 'Retirer la clé d’accès Mac' })
  expect(v.queryByRole('button', { name: 'Ajouter une clé d’accès' })).toBeNull()
  expect(v.getByText(/ouvre plbls.fr dans un navigateur à jour/)).toBeTruthy()
})

it('après une connexion récente, la double authentification se retire sans l’ancien téléphone', async () => {
  const appels = serveur({ '/otp/remove': [204, null] }, { email: 'lea@exemple.fr', email_editable: true, otp: true, recent_login: true, recovery_codes: 11, passkeys: null })
  const v = render(Identifiants, { nom: 'lea' })
  await fireEvent.click(await v.findByRole('button', { name: 'Retirer la double authentification' }))
  expect(v.queryByLabelText('Mot de passe actuel')).toBeNull()
  await fireEvent.submit(v.getByRole('button', { name: 'Retirer' }).closest('form')!)
  await v.findByText('Double authentification : désactivée')
  expect(appels.at(-1)!.corps).toEqual({})
})
