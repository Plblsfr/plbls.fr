import { router } from '$socle/lib/route.svelte'

export { router }

const adresse = (parties: (string | number | undefined)[], requete: Record<string, string | undefined> = {}) => {
  const q = new URLSearchParams(Object.entries(requete).filter((e): e is [string, string] => !!e[1])).toString()
  return `#/${parties.filter((p) => p !== undefined && p !== '').map((p) => encodeURIComponent(p!)).join('/')}${q ? `?${q}` : ''}`
}

export const hrefs = {
  accueil: () => '#/',
  page: (page: string, onglet?: string) => adresse([page, onglet]),
  personne: (sub?: string, requete?: Record<string, string | undefined>) => adresse(['personnes', 'comptes', sub], requete),
  service: (genre?: string, uuid?: string, vue?: string, requete?: Record<string, string | undefined>) => adresse(['services', 'etat', genre, uuid, vue], requete),
  role: (id?: string) => adresse(['personnes', 'roles'], { role: id }),
  retours: (signalement?: string) => adresse(['personnes', 'retours'], { signalement }),
  medias: (onglet?: string, id?: string, detail?: string | number) => adresse(['medias', onglet, id, detail]),
  entracte: (onglet: string, id?: string) => adresse(['medias', onglet, id]),
  surveillances: (id?: string) => adresse(['machines', 'surveillances'], { surveillance: id }),
  base: (serveur: string, base: string, schema?: string, table?: string) => adresse(['bases', serveur, base, schema, table]),
  requete: (serveur: string, base: string) => adresse(['bases', serveur, base], { vue: 'sql' }),
  journal: (onglet: string, requete?: Record<string, string | undefined>) => adresse(['journal', onglet], requete),
}

export interface Lieu { page: string; onglet: string; id: string; detail: string; suite: string }

export function lireLieu(hash: string): Lieu {
  const [page = '', onglet = '', id = '', detail = '', suite = ''] = hash.replace(/^#\/?/, '').split('?')[0].split('/').filter(Boolean).map(decodeURIComponent)
  return { page: page || 'accueil', onglet, id, detail, suite }
}

export const lieu = () => lireLieu(router.adresse)
