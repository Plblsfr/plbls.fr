import { router } from '../../socle/lib/route.svelte'
import type { ServiceInscrit } from '../../socle/registre'
import { tirelireApi, tirelireOn, type Operation, type TirelireMe } from './api'
import { dateCourte, montant } from './formats'
import { tirelire } from './tirelire.svelte'
import { hrefCategorie, hrefMois, hrefTirelire, ONGLETS, ongletActif, vueDe } from './vues'

const depense = (o: Operation) => (o.category || o.direction === 'debit' ? hrefCategorie(o.category ?? 'a_confirmer', o.counted_date) : hrefMois(o.counted_date))

export const serviceTirelire: ServiceInscrit = {
  id: 'tirelire',
  nom: 'Tirelire',
  quoi: 'budget',
  titre: 'Tirelire · comptes',
  nomLong: 'Tirelire, comptes',
  mots: 'budget argent comptes banque dépenses',
  icone: 'comptes',
  adresse: hrefTirelire(),
  configure: tirelireOn,
  moi: tirelireApi.me,
  apresAcces(moi: TirelireMe | null, ouvert) {
    tirelire.moi = moi
    if (!ouvert) tirelire.reinitialiser()
  },
  espace: () => import('./TirelireSpace.svelte'),
  onglets(section, id) {
    const actif = ongletActif(vueDe(section, id))
    return ONGLETS.map((o) => ({ href: o.href, label: o.label, actif: actif === o.id }))
  },
  motsDesPages: {
    [hrefTirelire('evolution')]: 'graphique historique',
    [hrefTirelire('abonnements')]: 'paiements réguliers prélèvements loyer',
    [hrefTirelire('import')]: 'relevé banque pdf',
  },
  contenus: {
    id: 'depenses', titre: 'Dépenses', icone: 'comptes',
    chercher: async (q) => (await tirelireApi.chercher(q)).map((o) => ({ id: String(o.id), titre: o.merchant_name ?? o.label, detail: `${dateCourte(o.counted_date)} · ${montant(o.amount, o.direction)}`, ouvrir: () => router.go(depense(o)) })),
  },
}
