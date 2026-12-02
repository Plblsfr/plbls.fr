import './styles/polices.css'
import './vendor/plbls-ui/plbls-ui.min.css'
import './vendor/plbls-ui/plbls-ui.esm.min.js'
import './styles/jetons.css'
import './styles/kit.css'
import './styles/console.css'
import { mount } from 'svelte'
import App from './App.svelte'
import { installerHoteConsole } from './lib/hote'
import { SessionConsole } from './lib/session.svelte'

const session = new SessionConsole()
installerHoteConsole(session)
void session.demarrer()

export default mount(App, { target: document.getElementById('console')!, props: { session } })
