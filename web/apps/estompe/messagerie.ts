import WatchPicker from './blocks/regarder-ensemble/WatchPicker.svelte'
import { seanceDuFilm } from './blocks/videos/seance'
import Avatar from './components/Avatar.svelte'
import ChoixDestinataire from './components/ChoixDestinataire.svelte'
import { envoyerA, personnesProposees, salonsProposes } from './lib/destinataires'
import { app } from './lib/store.svelte'
import { fournirMessagerie } from '../../socle/messagerie'

fournirMessagerie({
  ouverte: () => app.phase === 'ready',
  moi: () => (app.meId ? { id: app.meId, pseudo: app.pseudo, nom: app.nomDe(app.meId, app.pseudo) } : undefined),
  idDuCompte: (sub) => app.duCompte(sub)?.id,
  nomDuCompte: (sub, nom) => app.nomDuCompte(sub, nom),
  nomDuSalon: (serveur, salon) => app.details[serveur]?.channels.find((c) => c.id === salon)?.name,
  personnes: personnesProposees,
  salons: salonsProposes,
  envoyer: envoyerA,
  cinema: { ouvert: () => app.phase === 'ready' && app.cinemaOn, seance: seanceDuFilm, Fenetre: WatchPicker },
  Avatar,
  ChoixDestinataire,
})
