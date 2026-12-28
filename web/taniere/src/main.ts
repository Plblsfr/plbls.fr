import '@fontsource-variable/bricolage-grotesque'
import '@fontsource-variable/instrument-sans'
import '@fontsource-variable/jetbrains-mono'
import '$plbls/vendor/plbls-ui/plbls-ui.min.css'
import '$plbls/vendor/plbls-ui/plbls-ui.esm.min.js'
import '@plbls/ui-svelte/styles/jetons.css'
import '@plbls/ui-svelte/styles/kit.css'
import '$plbls/styles/acces.css'
import '$plbls/app.css'
import '$plbls/styles/vocal.css'
import '$plbls/styles/sablier.css'
import '$plbls/styles/permissions.css'
import './styles/admin-acces.css'
import './app.css'
import { mount } from 'svelte'
import { installerInfobulles } from '$plbls/lib/infobulle'
import { suivrePopovers } from '$plbls/lib/retour'
import App from './App.svelte'
import { router } from './lib/route.svelte'
import { appliquerTheme } from './lib/theme.svelte'

appliquerTheme()
installerInfobulles()
router.suivreLiens()
router.historique.suivreFenetres()
suivrePopovers()

mount(App, { target: document.getElementById('app')! })
