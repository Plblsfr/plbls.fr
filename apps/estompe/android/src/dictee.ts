import type { DicteeDriver, RappelsDictee } from '../../../../web/estompe/src/lib/platform'

export interface PontDictee { dicteeDisponible(langue: string): boolean; dicteeDemarrer(langue: string): string; dicteeArreter(): void }
type Evenement = { type: 'partiel' | 'final' | 'fin'; texte: string }
type Fenetre = { __griffonDictee?: (e: Evenement) => void }

export function dicteeAndroid(pont: () => PontDictee | undefined, fenetre: Fenetre = window as unknown as Fenetre): DicteeDriver {
  return {
    async disponible(langue) {
      const p = pont()
      return !!p && p.dicteeDisponible(langue)
    },
    async demarrer(langue, rappels: RappelsDictee) {
      const p = pont()
      if (!p) throw new Error('La dictée n’est pas disponible.')
      let fini = false
      fenetre.__griffonDictee = (e) => {
        if (fini) return
        if (e.type === 'partiel') rappels.partiel(e.texte)
        else if (e.type === 'final') rappels.final(e.texte)
        else {
          fini = true
          delete fenetre.__griffonDictee
          rappels.fin(e.texte || undefined)
        }
      }
      const refus = p.dicteeDemarrer(langue)
      if (refus) {
        fini = true
        delete fenetre.__griffonDictee
        throw new Error(refus)
      }
      return async () => { p.dicteeArreter() }
    },
  }
}
