import { confirmer } from '@plbls/ui-svelte'
import { MOT_EFFACER } from './sablier'

const saisie = { label: `Écris ${MOT_EFFACER} pour confirmer`, exiger: MOT_EFFACER }

export const confirmerMonEffacement = () => confirmer({
  titre: 'Effacer toutes tes stats ?',
  message: 'Tes stats, tes trophées, tes récaps et tes réglages de partage seront effacés pour toujours. Tes messages et ton historique Entracte ne bougent pas. Stats recommence à compter dès aujourd’hui. La liste de qui a consulté tes stats est gardée. Télécharge d’abord tes données si tu veux en garder une trace.',
  action: 'Effacer définitivement',
  destructif: true,
  saisie,
})

export const confirmerEffacementDe = (nom: string) => confirmer({
  titre: `Effacer les données de ${nom} ?`,
  message: 'Ses stats, ses trophées, ses récaps et ses réglages de partage seront effacés pour toujours. Rien d’autre n’est touché dans Entracte ou la messagerie. L’effacement est noté au journal, avec ton nom. Si le compte existe encore, Stats recommence à compter dès aujourd’hui. Un import d’historique rejoué ensuite serait compté de nouveau pour cette personne.',
  action: 'Effacer définitivement',
  destructif: true,
  saisie,
})
