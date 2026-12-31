import '@fontsource-variable/bricolage-grotesque'
import '@fontsource-variable/instrument-sans'
import '@fontsource-variable/jetbrains-mono'
import '$socle/vendor/plbls-ui/plbls-ui.min.css'
import '$socle/vendor/plbls-ui/plbls-ui.esm.min.js'
import '@plbls/ui-svelte/styles/jetons.css'
import '@plbls/ui-svelte/styles/kit.css'
import '$socle/styles/acces.css'
import '$socle/styles/app.css'
import '$socle/styles/gabarit.css'
import '$apps/estompe/styles/vocal.css'
import '$socle/styles/permissions.css'
import './styles/admin-acces.css'
import './app.css'
import { mount } from 'svelte'
import { installerInfobulles } from '$socle/lib/infobulle'
import { suivrePopovers } from '$socle/lib/retour'
import App from './App.svelte'
import { router } from './lib/route.svelte'
import { appliquerTheme } from './lib/theme.svelte'

appliquerTheme()
installerInfobulles()
router.suivreLiens()
router.historique.suivreFenetres()
suivrePopovers()

mount(App, { target: document.getElementById('app')! })
