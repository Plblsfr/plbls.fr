import type { DemandeConfirmation } from '@plbls/quai-ui'

type Reponse = { ok: boolean; valeur: string }

export const confirmation = $state<{ en: (DemandeConfirmation & { resoudre: (r: Reponse) => void }) | null }>({ en: null })

export function peutValider(d: DemandeConfirmation, valeur: string, coche: boolean): boolean {
  if (d.saisie?.exiger !== undefined && valeur.trim() !== d.saisie.exiger) return false
  return !d.case || coche
}

let courante: object | null = null

export function confirmer(d: DemandeConfirmation): Promise<boolean> {
  confirmation.en?.resoudre({ ok: false, valeur: '' })
  return new Promise((resoudre) => {
    const en = { ...d, resoudre: (r: Reponse) => { if (courante === en) confirmation.en = null; resoudre(r.ok) } }
    courante = en
    confirmation.en = en
  })
}
