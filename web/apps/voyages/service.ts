import { router } from '../../socle/lib/route.svelte'
import type { Reprise, ServiceInscrit } from '../../socle/registre'
import { hrefVoyages } from './adresses'
import { escaleOn, voyagesApi, type VoyageResume } from './api'
import { depotPour, feuillesHorsLigne, lireIndex } from './depot'
import FeuilleHorsLigne from './FeuilleHorsLigne.svelte'
import FeuillesHorsLigne from './FeuillesHorsLigne.svelte'
import VirageInvitation from './VirageInvitation.svelte'
import VoyageCard from './VoyageCard.svelte'
import { voyages } from './voyages.svelte'

const minuit = (t: number) => new Date(t).setHours(0, 0, 0, 0)
const jourEntier = new Intl.DateTimeFormat('fr-FR', { weekday: 'long', day: 'numeric', month: 'long' })

export function repriseVoyage(voyages: VoyageResume[], maintenant: number): Reprise | undefined {
  const prochain = voyages.filter((v) => v.depart_at && Date.parse(v.depart_at) >= minuit(maintenant)).sort((a, b) => Date.parse(a.depart_at!) - Date.parse(b.depart_at!))[0]
  return prochain && { id: 'voyage', icone: 'voyages', titre: prochain.titre, detail: `Départ ${jourEntier.format(new Date(prochain.depart_at!))}`, href: hrefVoyages('v', prochain.id) }
}

export const serviceEscale: ServiceInscrit = {
  id: 'voyages',
  nom: 'Voyages',
  quoi: 'trajets',
  titre: 'Voyages · itinéraires en voiture',
  nomLong: 'Voyages, itinéraires en voiture',
  mots: 'trajet itinéraire route gps voiture',
  icone: 'voyages',
  adresse: hrefVoyages(),
  configure: escaleOn,
  moi: voyagesApi.me,
  pourCompte: (id) => void voyages.demarrer(id),
  espace: () => import('./VoyagesSpace.svelte'),
  onglets: (section) => [
    { href: hrefVoyages(), label: 'Voyages', actif: section !== 'vehicules' },
    { href: hrefVoyages('vehicules'), label: 'Véhicules', actif: section === 'vehicules' },
  ],
  reglages: [hrefVoyages('vehicules')],
  motsDesPages: { [hrefVoyages('vehicules')]: 'mes véhicules voiture consommation' },
  contenus: {
    id: 'voyages', titre: 'Voyages', icone: 'voyages',
    lire: async () => (await voyagesApi.liste()).map((v) => ({ id: v.id, titre: v.titre, detail: v.lieux?.join(', '), mots: v.lieux?.join(' '), ouvrir: () => router.go(hrefVoyages('v', v.id)) })),
  },
  reprise: async (maintenant) => repriseVoyage(await voyagesApi.liste(), maintenant),
  cartes: { partage: VoyageCard },
  carteApplication: VirageInvitation,
  horsLigne: {
    nombre: () => feuillesHorsLigne().length,
    rien: 'Aucune feuille de route n’est enregistrée sur cet appareil.',
    absent: 'Ce voyage n’est pas enregistré sur cet appareil.',
    demande: (section, id) => (section === 'v' || section === 'partage' ? id : undefined),
    async contient(id) {
      const index = lireIndex()
      return !!index && !!(await depotPour(index.compte).lire(id))
    },
    Page: FeuilleHorsLigne,
    Liste: FeuillesHorsLigne,
  },
}
