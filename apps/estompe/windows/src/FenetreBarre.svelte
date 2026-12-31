<script lang="ts">
  import { onMount } from 'svelte'
  import BoutonsFenetre from './BoutonsFenetre.svelte'
  import { ENTETES, INTERACTIFS } from './entetes'
  import { type FenetrePleinEcran, pleinEcranFenetre } from './plein-ecran'

  let maximisee = $state(false)

  const fenetre = async () => (await import('@tauri-apps/api/window')).getCurrentWindow()

  async function majEtat() {
    maximisee = await (await fenetre()).isMaximized().catch(() => maximisee)
  }

  async function fenetrePleinEcran(): Promise<FenetrePleinEcran> {
    const f = await fenetre()
    return {
      isMaximized: () => f.isMaximized(),
      isFullscreen: () => f.isFullscreen(),
      maximize: () => f.maximize(),
      unmaximize: () => f.unmaximize(),
      setShadow: (actif) => f.setShadow(actif),
      setFullscreen: (actif) => f.setFullscreen(actif),
      cadre: async () => {
        const [position, taille] = await Promise.all([f.outerPosition(), f.outerSize()])
        return { x: position.x, y: position.y, largeur: taille.width, hauteur: taille.height }
      },
      ecran: async () => {
        const m = await (await import('@tauri-apps/api/window')).currentMonitor()
        return m && { x: m.position.x, y: m.position.y, largeur: m.size.width, hauteur: m.size.height }
      },
    }
  }

  function saisir(e: MouseEvent) {
    if (e.button !== 0 || !(e.target instanceof Element)) return
    if (document.fullscreenElement || transition || basculer.actif()) return
    const entete = e.target.closest(ENTETES)
    if (!entete) return
    const interactif = e.target.closest(INTERACTIFS)
    if (interactif && entete.contains(interactif)) return
    if (entete.classList.contains('acces') && e.clientY > 60) return
    e.preventDefault()
    void fenetre().then((f) => (e.detail === 2 ? f.toggleMaximize() : f.startDragging()))
  }

  const basculer = pleinEcranFenetre()

  let transition = false

  async function pleinEcran() {
    if (transition) return
    const element = document.fullscreenElement
    transition = true
    try {
      await basculer(await fenetrePleinEcran(), !!element)
      if (element && element.isConnected && !document.fullscreenElement) await element.requestFullscreen().catch(() => {})
    } finally {
      transition = false
    }
    if (!document.fullscreenElement && !element) return
    if (!document.fullscreenElement) await basculer(await fenetrePleinEcran(), false)
  }

  onMount(() => {
    document.addEventListener('mousedown', saisir)
    document.addEventListener('fullscreenchange', pleinEcran)
    void majEtat()
    let retire: (() => void) | undefined
    void fenetre().then((f) => f.onResized(() => void majEtat())).then((r) => (retire = r))
    return () => {
      document.removeEventListener('mousedown', saisir)
      document.removeEventListener('fullscreenchange', pleinEcran)
      retire?.()
    }
  })
</script>

<BoutonsFenetre
  {maximisee}
  reduire={async () => (await fenetre()).minimize()}
  agrandir={async () => { if (!basculer.actif()) await (await fenetre()).toggleMaximize() }}
  fermer={async () => (await fenetre()).close()}
/>
