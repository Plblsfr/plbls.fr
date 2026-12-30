import { router } from '../../socle/lib/route.svelte'
import type { ServiceInscrit } from '../../socle/registre'
import { hrefStats } from './adresses'
import { suivreUtilisation } from './battement'
import { liensSablier, lienSablierActif, sablierApi, sablierOn, type SablierMe } from './sablier'
import { sablier } from './sablier.svelte'
import SablierProfil from './SablierProfil.svelte'

async function trophees() {
  const t = await sablierApi.trophees()
  const tous = [...t.in_progress.map((x) => ({ x, detail: 'En cours' })), ...t.unlocked.map((x) => ({ x, detail: 'Gagné' }))]
  return [...new Map(tous.map((e) => [e.x.key, e])).values()].map(({ x, detail }) => ({ id: x.key, titre: x.name, detail, ouvrir: () => router.go(`${hrefStats('trophees')}?q=${encodeURIComponent(x.name)}`) }))
}

export const serviceSablier: ServiceInscrit = {
  id: 'stats',
  nom: 'Stats',
  quoi: 'temps de jeu',
  titre: 'Stats · temps de jeu',
  nomLong: 'Stats, temps de jeu',
  mots: 'jeux temps de jeu trophées récap',
  icone: 'stats',
  adresse: hrefStats(),
  configure: sablierOn,
  moi: sablierApi.me,
  apresAcces(moi: SablierMe | null, ouvert) {
    sablier.moi = moi
    if (moi && ouvert) void sablier.chargerNonVus()
    else if (!ouvert) sablier.reinitialiser()
  },
  espace: () => import('./SablierSpace.svelte'),
  onglets(section) {
    const liens = liensSablier(sablier.nonVus, !!sablier.moi?.permissions.admin)
    return liens.map((l) => ({ href: hrefStats(l.id), label: l.label, actif: lienSablierActif(l.id, section, liens), nouveau: l.nouveau }))
  },
  signal: () => ({ pastille: sablier.pastille ? 'Du nouveau dans Stats' : '' }),
  reglages: [hrefStats('partage')],
  motsDesPages: {
    [hrefStats()]: 'temps actif cette semaine chiffres',
    [hrefStats('trophees')]: 'médailles collection',
    [hrefStats('recaps')]: 'bilan mois année',
    [hrefStats('partage')]: 'ce que je montre de mes stats confidentialité',
  },
  contenus: { id: 'trophees', titre: 'Trophées', icone: 'trophee', lire: trophees },
  suivreUtilisation,
  profil: {
    Carte: SablierProfil,
    reglages: hrefStats('partage'),
    charger() { if (sablier.moi?.permissions.access && !sablier.partage) void sablier.chargerPartage() },
    montre: (cle) => (sablier.moi?.permissions.access ? sablier.partage?.badges?.find((b) => b.key === cle)?.shared : undefined),
    montrer: (cle, oui) => sablier.partager({ badges: { [cle]: oui } }),
  },
}
