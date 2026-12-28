import type { CleCreee, OptionsCle } from '../../../../web/estompe/src/lib/platform'
import { invoke } from '../../crates/core/ts/tauri'

const versB64 = (octets: Iterable<number>) => btoa(String.fromCharCode(...octets)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '')
const deB64 = (texte: string) => Array.from(atob(texte.replace(/-/g, '+').replace(/_/g, '/')), (c) => c.charCodeAt(0))

export async function creerCle(o: OptionsCle): Promise<CleCreee> {
  const client = [...new TextEncoder().encode(JSON.stringify({ type: 'webauthn.create', challenge: o.challenge, origin: location.origin, crossOrigin: false }))]
  try {
    const r = await invoke<{ id: number[]; attestation: number[] }>('cle_creer', {
      demande: { rp_id: o.rp.id, rp_nom: o.rp.name, compte_id: deB64(o.user.id), compte_nom: o.user.name, algorithmes: o.pubKeyCredParams.map((p) => p.alg), deja: (o.excludeCredentials ?? []).map((c) => deB64(c.id)), client },
    })
    return { id: versB64(r.id), client_data: versB64(client), attestation_object: versB64(r.attestation) }
  } catch (nom) {
    throw Object.assign(new Error(String(nom)), { name: String(nom) })
  }
}
