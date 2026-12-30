import type { IconName } from '@plbls/ui-svelte'
import { platform } from '../../../socle/lib/platform'
import { classer, rang, trier } from '../../../apps/estompe/lib/search'
import { app } from '../../../apps/estompe/lib/store.svelte'
import { CONTENUS_MAX, servicesInscrits, type Contenu, type Source } from '../../../socle/registre'

export interface Groupe { id: string; titre: string; icone: IconName; q: string; items: Contenu[] }

export function sources(): Source[] {
  const liste: (Source | false)[] = [
    ...servicesInscrits().map((s) => app.ouvert(s.id) && !!s.contenus && s.contenus),
    ...platform.spaces.map((e): Source | false => !!e.contenus && e.visible() && { id: e.id, titre: e.title, icone: e.icon, lire: e.contenus }),
  ]
  return liste.filter((s) => !!s)
}

export const correspond = (c: Contenu, q: string) => rang(q, c.titre, c.mots) >= 0

export function chercheur(depuis: readonly Source[]) {
  const listes = new Map<string, Promise<Contenu[]>>()
  let tour = 0

  function lire(s: Source & { lire(): Promise<Contenu[]> }) {
    const deja = listes.get(s.id)
    if (deja) return deja
    const p = s.lire()
    listes.set(s.id, p)
    p.catch(() => listes.delete(s.id))
    return p
  }

  const trouver = async (s: Source, q: string) =>
    'lire' in s ? classer(await lire(s), q, (c) => [c.titre, c.mots]) : trier(await s.chercher(q), q, (c) => [c.titre, c.mots])

  return {
    chercher(q: string, recevoir: (g: Groupe) => void) {
      const mien = ++tour
      for (const s of depuis) {
        void trouver(s, q).catch(() => []).then((items) => {
          if (mien === tour) recevoir({ id: s.id, titre: s.titre, icone: s.icone, q, items: items.slice(0, CONTENUS_MAX) })
        })
      }
      return depuis.length
    },
    ranger: (groupes: Groupe[]) => depuis.flatMap((s) => groupes.filter((g) => g.id === s.id)),
    annuler() { tour++ },
  }
}
