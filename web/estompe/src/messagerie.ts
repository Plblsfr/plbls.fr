import Avatar from './components/Avatar.svelte'
import ChoixDestinataire from './components/ChoixDestinataire.svelte'
import { envoyerA, personnesProposees, salonsProposes } from './lib/destinataires'
import { app } from './lib/store.svelte'
import { fournirMessagerie } from './socle/messagerie'

fournirMessagerie({
  idDuCompte: (sub) => app.duCompte(sub)?.id,
  nomDuCompte: (sub, nom) => app.nomDuCompte(sub, nom),
  personnes: personnesProposees,
  salons: salonsProposes,
  envoyer: envoyerA,
  Avatar,
  ChoixDestinataire,
})
