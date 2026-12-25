import type { MenuItem } from '@plbls/ui-svelte'

export interface Activite { cle: 'watch' | 'music' | 'dessin'; nom: string; aide: string; icone: 'tele' | 'note' | 'pinceau'; run: () => void }

export interface Ensemble {
  regarde: boolean
  ecoute: boolean
  dessine: boolean
  peutDessiner: boolean
  peutPartager: boolean
  sansPartage: boolean
  lancer: (type: 'watch' | 'music') => void
  dessiner: () => void
}

export function activites(e: Ensemble): Activite[] {
  const toutes: (Activite | false)[] = [
    !e.regarde && { cle: 'watch', nom: 'Regarder ensemble', aide: 'La même vidéo pour tout le salon', icone: 'tele', run: () => e.lancer('watch') },
    !e.ecoute && { cle: 'music', nom: 'Écouter ensemble', aide: 'La même musique pour tout le salon', icone: 'note', run: () => e.lancer('music') },
    e.peutDessiner && !e.dessine && { cle: 'dessin', nom: 'Dessiner ensemble', aide: 'Un mot à dessiner, les autres devinent', icone: 'pinceau', run: e.dessiner },
  ]
  return toutes.filter((a): a is Activite => !!a)
}

export function menuEnsemble(e: Ensemble): MenuItem[] {
  const menu: MenuItem[] = activites(e).map(({ nom, aide, icone, run }) => ({ label: nom, aide, icone, run }))
  if (e.peutPartager && e.sansPartage) menu.push({ label: 'Partager ton écran', aide: 'Se fait depuis un ordinateur', icone: 'ecran', inactif: true, sep: menu.length > 0, run: () => {} })
  return menu
}
