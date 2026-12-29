import { router } from '$plbls/lib/route.svelte'

export { router }

const adresse = (parties: (string | number | undefined)[], requete: Record<string, string | undefined> = {}) => {
  const q = new URLSearchParams(Object.entries(requete).filter((e): e is [string, string] => !!e[1])).toString()
  return `#/${parties.filter((p) => p !== undefined && p !== '').map((p) => encodeURIComponent(p!)).join('/')}${q ? `?${q}` : ''}`
}

export const hrefs = {
  accueil: () => '#/',
  page: (page: string, onglet?: string) => adresse([page, onglet]),
  personne: (sub: string) => adresse(['personnes', sub]),
  statistiques: (sub: string) => adresse(['personnes', sub, 'statistiques']),
  role: (id?: string) => adresse(['droits'], { role: id }),
  retours: (signalement?: string) => adresse(['retours'], { signalement }),
  trophees: (id?: string | number) => adresse(['contenu', 'trophees', id]),
  medias: (onglet?: string, id?: string, detail?: string | number) => adresse(['medias', onglet, id, detail]),
  surveillances: (id?: string) => adresse(['machines', 'surveillances'], { surveillance: id }),
  journal: (onglet: string, requete?: Record<string, string | undefined>) => adresse(['journal', onglet], requete),
}

export interface Lieu { page: string; onglet: string; id: string; detail: string }

export function lireLieu(hash: string): Lieu {
  const [page = '', onglet = '', id = '', detail = ''] = hash.replace(/^#\/?/, '').split('?')[0].split('/').filter(Boolean).map(decodeURIComponent)
  return { page: page || 'accueil', onglet, id, detail }
}

export const lieu = () => lireLieu(router.adresse)
