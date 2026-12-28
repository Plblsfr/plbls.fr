import { expect, it, vi } from 'vitest'
import type { OptionsCle } from '../../../../web/estompe/src/lib/platform'
import { creerCle } from './cles'

const invoke = vi.hoisted(() => vi.fn())
vi.mock('../../crates/core/ts/tauri', () => ({ invoke }))

const options: OptionsCle = { challenge: 'defi', rp: { id: 'plbls.fr', name: 'plbls.fr' }, user: { id: '-_8', name: 'lea', displayName: 'lea' }, pubKeyCredParams: [{ type: 'public-key', alg: -7 }], excludeCredentials: [{ type: 'public-key', id: 'AQI' }] }

it('passe la demande à Windows et encode la réponse', async () => {
  invoke.mockResolvedValue({ id: [251, 255], attestation: [1, 2] })
  const r = await creerCle(options)
  const { demande } = invoke.mock.calls[0][1]
  expect(demande).toMatchObject({ rp_id: 'plbls.fr', compte_id: [251, 255], algorithmes: [-7], deja: [[1, 2]] })
  expect(JSON.parse(new TextDecoder().decode(new Uint8Array(demande.client)))).toMatchObject({ type: 'webauthn.create', challenge: 'defi', origin: location.origin })
  expect(r).toMatchObject({ id: '-_8', attestation_object: 'AQI' })
})

it('garde le nom de l’erreur de Windows', async () => {
  invoke.mockRejectedValue('NotAllowedError')
  await expect(creerCle(options)).rejects.toMatchObject({ name: 'NotAllowedError' })
})
