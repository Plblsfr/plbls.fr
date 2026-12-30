import '../../socle/platform-init'
import '@fontsource-variable/bricolage-grotesque'
import '@fontsource-variable/instrument-sans'
import '@fontsource-variable/jetbrains-mono'
import '../../socle/vendor/plbls-ui/plbls-ui.min.css'
import '../../socle/vendor/plbls-ui/plbls-ui.esm.min.js'
import '@plbls/ui-svelte/styles/jetons.css'
import '@plbls/ui-svelte/styles/kit.css'
import '../../socle/styles/emoji.css'
import '../../socle/styles/acces.css'
import '../../socle/styles/app.css'
import '../../socle/styles/gabarit.css'
import '../../apps/estompe/styles/vocal.css'
import '../../apps/stats/stats.css'
import '../../apps/tirelire/tirelire.css'
import '../../apps/pellicule/pellicule.css'
import '../../apps/voyages/voyages.css'
import './styles/parametres.css'
import '../../apps/estompe/styles/messagerie.css'
import '../../socle/styles/permissions.css'
import { mount } from 'svelte'
import './services'
import App from './App.svelte'
import { startActivity } from '../../apps/estompe/blocks/activite-statut/activity.svelte'
import { debug } from '../../socle/lib/debuglog.svelte'
import { installerInfobulles } from '../../socle/lib/infobulle'
import { platform } from '../../socle/lib/platform'
import { router } from '../../socle/lib/route.svelte'
import { suivrePleinEcran, suivrePopovers } from '../../socle/lib/retour'
import { startViewport } from '../../socle/lib/viewport'
import { updater } from './lib/updater.svelte'

// Fenêtres annexes de la plateforme (overlays) : page légère, sans session ni mises à jour.
const aux = platform.windows[location.hash]
installerInfobulles()
platform.installer?.()
if (!aux) {
  startViewport()
  router.suivreLiens()
  if (!platform.retourNatif) {
    router.historique.suivreFenetres()
    suivrePleinEcran()
    suivrePopovers()
  }
  debug.start() // mode debug : rétabli tel que laissé
  platform.auth?.setup() // apps natives : Bearer au lieu du cookie de session
  updater.start() // version déclarée à l'API, mises à jour
  platform.start() // ce que la plateforme lance au démarrage
  startActivity() // jeu en cours (si la plateforme sait le détecter) et morceau écouté
}

export default mount(aux ?? App, { target: document.getElementById('app')! })
