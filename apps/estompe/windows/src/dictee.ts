import type { DicteeDriver } from '../../../../web/estompe/src/lib/platform'

export type EvenementDictee = { type: 'partiel' | 'final' | 'fin'; texte: string; session: number }
export type Appel = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>
export type Ecoute = (nom: string, rappel: (e: EvenementDictee) => void) => Promise<() => void>

export function dicteeWindows(appel: Appel, ecoute: Ecoute): DicteeDriver {
  return {
    async disponible(langue) {
      try { return await appel<boolean>('dictee_disponible', { langue }) } catch { return false }
    },
    async demarrer(langue, rappels) {
      let session: number | null = null
      let fini = false
      const tampon: EvenementDictee[] = []
      let oublier: (() => void) | null = null
      const traiter = (e: EvenementDictee) => {
        if (fini || e.session !== session) return
        if (e.type === 'partiel') rappels.partiel(e.texte)
        else if (e.type === 'final') rappels.final(e.texte)
        else {
          fini = true
          oublier?.()
          rappels.fin(e.texte || undefined)
        }
      }
      oublier = await ecoute('dictee', (e) => { if (session === null) tampon.push(e); else traiter(e) })
      try {
        session = await appel<number>('dictee_demarrer', { langue })
      } catch (e) {
        fini = true
        oublier()
        throw e instanceof Error ? e : new Error(String(e))
      }
      for (const e of tampon.splice(0)) traiter(e)
      return async () => { await appel('dictee_arreter') }
    },
  }
}
