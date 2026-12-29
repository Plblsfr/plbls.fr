import '@fontsource-variable/bricolage-grotesque'
import '@fontsource-variable/instrument-sans'
import '@fontsource-variable/jetbrains-mono'
import '../../vendor/plbls-ui/plbls-ui.min.css'
import '../../vendor/plbls-ui/plbls-ui.esm.min.js'
import '@plbls/ui-svelte/styles/jetons.css'
import '@plbls/ui-svelte/styles/kit.css'
import '../../styles/acces.css'
import '../../app.css'
import '../../styles/gabarit.css'
import { mount } from 'svelte'
import { config } from '../../lib/config'
import { installerInfobulles } from '../../lib/infobulle'
import { platform } from '../../lib/platform'
import { suivrePleinEcran, suivrePopovers } from '../../lib/retour'
import { router } from '../../lib/route.svelte'
import { startViewport } from '../../lib/viewport'
import { inscrire, type ServiceInscrit } from '../registre'
import { installation } from './installation.svelte'
import Solo from './Solo.svelte'

export function demarrerSolo(service: ServiceInscrit) {
  config.webUrl ||= location.origin
  inscrire(service)
  router.relire()
  installation.suivre()
  installerInfobulles()
  startViewport()
  router.suivreLiens()
  router.historique.suivreFenetres()
  suivrePleinEcran()
  suivrePopovers()
  platform.start()
  mount(Solo, { target: document.getElementById('app')!, props: { service } })
}
