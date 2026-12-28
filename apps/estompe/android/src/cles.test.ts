import { expect, it, vi } from 'vitest'
import type { OptionsCle } from '../../../../web/estompe/src/lib/platform'
import { creerCle } from './cles'

const appel = vi.hoisted(() => vi.fn())
vi.mock('./bridge', () => ({ nativeSession: () => appel }))

const options: OptionsCle = { challenge: 'defi', rp: { id: 'plbls.fr', name: 'plbls.fr' }, user: { id: 'AQ', name: 'lea', displayName: 'lea' }, pubKeyCredParams: [] }

it('rend la clé créée par Android', async () => {
  appel.mockResolvedValue({ status: 200, reponse: JSON.stringify({ id: 'abc', response: { clientDataJSON: 'c', attestationObject: 'a' } }) })
  expect(await creerCle(options)).toEqual({ id: 'abc', client_data: 'c', attestation_object: 'a' })
  expect(appel).toHaveBeenCalledWith({ op: 'passkey', options: JSON.stringify(options) })
})

it('garde le nom de l’erreur', async () => {
  appel.mockResolvedValue({ status: 400, error: 'NotAllowedError' })
  await expect(creerCle(options)).rejects.toMatchObject({ name: 'NotAllowedError' })
})
