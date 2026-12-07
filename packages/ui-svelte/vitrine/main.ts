import '@fontsource-variable/bricolage-grotesque'
import '@fontsource-variable/instrument-sans'
import '@fontsource-variable/jetbrains-mono'
import '../../ui/src/scss/plbls-ui.scss'
import '../../ui/src/js/index.js'
import '../src/styles/jetons.css'
import '../src/styles/kit.css'
import { mount } from 'svelte'
import Vitrine from './Vitrine.svelte'

mount(Vitrine, { target: document.getElementById('vitrine')!, props: { autonome: true } })
