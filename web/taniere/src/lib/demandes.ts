import { confirmer } from '@plbls/ui-svelte'
import { notify } from '$socle/lib/ui'
import type { DemandeAcces } from '$apps/estompe/lib/types'
import { ecrire, enc, executer } from './acces.svelte'
import { aTraiter } from './atraiter.svelte'
import { PLBLS } from './droits'

export async function donnerEntree(sub: string, nom: string): Promise<boolean> {
  const r = await executer(ecrire<{ can_enter: boolean }>('POST', `/accounts/${enc(sub)}/access`))
  if (!r) return false
  if (r.can_enter) notify.ok(`${nom} peut entrer dans Plbls.`)
  else notify.fail(`Un refus empêche encore ${nom} d'entrer. Regarde sa fiche.`)
  return r.can_enter
}

export async function accepter(d: DemandeAcces): Promise<void> {
  if (d.permission === PLBLS) await donnerEntree(d.sub, d.name)
  else await executer(ecrire('POST', '/rules', { subject_kind: 'account', subject_id: d.sub, permission: d.permission, resource: '*', effect: 'allow', note: '' }), `Accès donné à ${d.name}.`)
  await aTraiter.relire()
}

export async function refuser(d: DemandeAcces): Promise<void> {
  if (!(await confirmer({ titre: 'Refuser la demande', message: `Refuser la demande de ${d.name} ?`, action: 'Refuser', destructif: true }))) return
  await executer(ecrire('DELETE', `/access-requests/${enc(d.id)}`), `La demande de ${d.name} est refusée.`)
  await aTraiter.relire()
}
