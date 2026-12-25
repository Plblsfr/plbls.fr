export type Demande = {
  titre: string
  message?: string
  action?: string
  refus?: string
  annuler?: string
  destructif?: boolean
  saisie?: { label: string; valeur?: string; exiger?: string; requis?: string; verifier?: (valeur: string) => string | Promise<string> }
  case?: string
}

type Reponse = { ok: boolean; refus?: boolean; valeur: string }

export const confirmation = $state<{ en: (Demande & { resoudre: (r: Reponse) => void }) | null }>({ en: null })

export function peutValider(d: Demande, valeur: string, coche: boolean): boolean {
  if (d.saisie?.exiger !== undefined && valeur.trim().toLowerCase() !== d.saisie.exiger.trim().toLowerCase()) return false
  if (d.saisie?.requis && !valeur.trim()) return false
  return !d.case || coche
}

let courante: object | null = null

function demander(d: Demande): Promise<Reponse> {
  confirmation.en?.resoudre({ ok: false, valeur: '' })
  return new Promise((resoudre) => {
    const en = {
      ...d,
      resoudre: (r: Reponse) => {
        if (courante === en) confirmation.en = null
        resoudre(r)
      },
    }
    courante = en
    confirmation.en = en
  })
}

export const confirmer = async (d: Demande) => (await demander(d)).ok

export async function garder(message: string, enregistrer: () => Promise<boolean>): Promise<boolean> {
  const r = await demander({ titre: 'Garder tes changements ?', message, action: 'Enregistrer', refus: 'Abandonner' })
  return !!r.refus || (r.ok && (await enregistrer()))
}

export async function saisir(d: Demande & { saisie: NonNullable<Demande['saisie']> }): Promise<string | null> {
  const r = await demander(d)
  return r.ok ? r.valeur : null
}
