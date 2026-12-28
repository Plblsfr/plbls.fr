import type { CleCreee, OptionsCle } from '../../../../web/estompe/src/lib/platform'
import { nativeSession } from './bridge'

export async function creerCle(options: OptionsCle): Promise<CleCreee> {
  const r = await nativeSession()?.({ op: 'passkey', options: JSON.stringify(options) })
  if (!r?.reponse) throw Object.assign(new Error(r?.error ?? 'pont absent'), { name: r?.error ?? 'NotSupportedError' })
  const { id, response } = JSON.parse(r.reponse) as RegistrationResponseJSON
  return { id, client_data: response.clientDataJSON, attestation_object: response.attestationObject }
}
