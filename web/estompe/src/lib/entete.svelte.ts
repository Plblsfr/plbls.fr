import type { EntetePage } from '@plbls/ui-svelte'
import { getContext, setContext, type ComponentProps } from 'svelte'

export type ContexteEntete = { menu: () => void; chercher?: () => void; titre?: () => string | undefined; nonLus?: () => number }
export type PartieEntete = Partial<Omit<ComponentProps<typeof EntetePage>, 'onmenu'>>

const CLE = Symbol('entete')

export const poserEntete = (c: ContexteEntete) => setContext(CLE, c)
export const lireEntete = () => getContext<ContexteEntete | undefined>(CLE)

class Complement {
  partie = $state.raw<PartieEntete>({})
}
export const complement = new Complement()

let courante: PartieEntete | undefined

export function completerEntete(lire: () => PartieEntete) {
  $effect.pre(() => {
    const partie = lire()
    complement.partie = courante = partie
    return () => { if (courante === partie) complement.partie = courante = {} }
  })
}
