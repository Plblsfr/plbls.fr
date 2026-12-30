<script lang="ts">
  import { onMount } from 'svelte'
  import BoutonsFenetre from '../../windows/src/BoutonsFenetre.svelte'
  import { ENTETES, INTERACTIFS } from '../../windows/src/entetes'
  import { invoke } from '../../crates/core/ts/tauri'
  import { ecouter } from './pont'

  const BANDEAUX = ENTETES.split(', ').filter((s) => s !== '.acces').join(', ')
  const FLOTTANTS = ':is([role="menu"], [role="dialog"], [role="alertdialog"]):not([popover], [hidden] *), :popover-open, .film-player, .lightbox, :fullscreen'

  let maximisee = $state(false)

  function enDernier(noeud: HTMLElement) {
    document.body.append(noeud)
    return { destroy: () => noeud.remove() }
  }

  onMount(() => {
    const prises = new CSSStyleSheet()
    prises.replaceSync(`
      html:not(:has(${FLOTTANTS})) :is(${BANDEAUX}), html:not(:has(${BANDEAUX}, ${FLOTTANTS})) .prise { -webkit-app-region: drag; }
      :is(${BANDEAUX}) :is(${INTERACTIFS}), .barre-fenetre { -webkit-app-region: no-drag; }
    `)
    document.adoptedStyleSheets.push(prises)
    const arreter = ecouter<boolean>('maximisee', (v) => { maximisee = v })
    void invoke<boolean>('fenetre_maximisee').then((v) => { maximisee = v })
    return () => {
      arreter()
      document.adoptedStyleSheets = document.adoptedStyleSheets.filter((f) => f !== prises)
    }
  })
</script>

<div class="prise"></div>
<div use:enDernier>
  <BoutonsFenetre {maximisee} reduire={() => invoke('fenetre_reduire')} agrandir={() => invoke('fenetre_agrandir')} fermer={() => invoke('fenetre_fermer')} />
</div>

<style>
  .prise { position: fixed; inset: 0 0 auto; height: 40px; pointer-events: none; }
</style>
