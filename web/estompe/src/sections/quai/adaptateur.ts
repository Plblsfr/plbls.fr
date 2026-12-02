import { installerHoteQuai, type HoteQuai } from '@plbls/quai-ui'
import Icon from '../../components/Icon.svelte'
import Loader from '../../components/Loader.svelte'
import Modal from '../../components/Modal.svelte'
import { fluxAt, requestAt } from '../../lib/api'
import { config } from '../../lib/config'
import { confirmer } from '../../lib/confirm.svelte'
import { hrefs, router } from '../../lib/route.svelte'
import { messageOf, notify } from '../../lib/ui'

export const QUAI_URL = config.quaiUrl
export const quaiOn = () => !!QUAI_URL

export const hoteEstompe: HoteQuai = {
  client: {
    requete: (methode, chemin, corps) => requestAt(QUAI_URL, methode, chemin, corps),
    flux: (chemin, signal) => fluxAt(QUAI_URL, chemin, signal),
  },
  notifications: notify,
  confirmer,
  messageErreur: messageOf,
  navigation: { lien: hrefs.quai, aller: (href) => router.go(href) },
  composants: { Icone: Icon, Chargement: Loader, Fenetre: Modal },
}

installerHoteQuai(hoteEstompe)

export { lienQuaiActif, liensQuai, permissionsQuai, QuaiEcrans, quaiApi, type QuaiDroits } from '@plbls/quai-ui'
