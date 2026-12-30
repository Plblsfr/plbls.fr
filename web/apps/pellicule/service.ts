import { pluriel } from '@plbls/ui-svelte'
import { router } from '../../socle/lib/route.svelte'
import { recent, type Reprise, type ServiceInscrit } from '../../socle/registre'
import { pelliculeApi, pelliculeOn, type Album } from './api'
import { pellicule } from './pellicule.svelte'
import { hrefPellicule, LIENS, lienActif, vueDe } from './vues'

export function repriseAlbum(albums: Album[], maintenant: number): Reprise | undefined {
  const dernier = albums.filter((a) => a.count > 0 && recent(a.updated_at, maintenant)).sort((a, b) => Date.parse(b.updated_at) - Date.parse(a.updated_at))[0]
  return dernier && { id: 'album', icone: 'pellicule', titre: dernier.name, detail: `Album, ${dernier.count} photo${dernier.count > 1 ? 's' : ''}`, href: hrefPellicule('album', dernier.id) }
}

export const servicePellicule: ServiceInscrit = {
  id: 'pellicule',
  nom: 'Pellicule',
  quoi: 'photos',
  titre: 'Pellicule · photos',
  nomLong: 'Pellicule, photos',
  mots: 'photos vidéos images',
  icone: 'pellicule',
  adresse: hrefPellicule(),
  configure: pelliculeOn,
  moi: pelliculeApi.me,
  apresAcces(moi, ouvert) {
    if (moi) pellicule.moi = moi.sub
    if (!ouvert) pellicule.reinitialiser()
  },
  espace: () => import('./PelliculeSpace.svelte'),
  onglets(section, id) {
    const actif = lienActif(vueDe(section, id))
    return LIENS.map((l) => ({ href: l.href, label: l.label, actif: actif === l.id }))
  },
  motsDesPages: {
    [hrefPellicule('personnes')]: 'visages gens',
    [hrefPellicule('carte')]: 'lieux endroits',
    [hrefPellicule('corbeille')]: 'supprimées',
  },
  contenus: {
    id: 'albums', titre: 'Albums', icone: 'pellicule',
    lire: async () => (await pelliculeApi.albums()).map((a) => ({ id: a.id, titre: a.name, detail: `${a.count} photo${a.count > 1 ? 's' : ''}`, ouvrir: () => router.go(hrefPellicule('album', a.id)) })),
  },
  reprise: async (maintenant) => repriseAlbum(await pelliculeApi.albums(), maintenant),
  partages: {
    album: {
      phrase: 'Je t’ai partagé un album',
      icone: 'image',
      async lire(id) {
        const { album } = await pelliculeApi.album(id)
        return { titre: album.name, detail: pluriel(album.count, 'photo') }
      },
    },
  },
  photos: {
    action: 'Ajouter à Pellicule',
    recevoir: (fichiers) => void pellicule.importer(fichiers),
    fenetre: () => import('./PelliculeImport.svelte'),
  },
}
