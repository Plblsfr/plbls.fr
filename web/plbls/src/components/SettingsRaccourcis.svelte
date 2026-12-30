<script lang="ts">
  import { app } from '../../../apps/estompe/lib/store.svelte'
  import { platform } from '../../../socle/lib/platform'

  const discussions = $derived(app.phase !== 'sections')
  const liste = $derived([
    ['Ctrl K', 'Rechercher partout'],
    ...(discussions ? [['Ctrl Alt ↑ ou ↓', 'Passer au serveur précédent ou suivant'], ['Ctrl .', 'Montrer ou masquer le panneau de droite']] : []),
    ...(platform.reportShortcut ? [['Ctrl Alt B', 'Signaler un bug']] : []),
    ['Échap', 'Fermer ce qui est ouvert'],
  ])
</script>

<section class="p-section raccourcis">
  <h3 class="p-sec">Raccourcis du clavier</h3>
  <dl class="p-carte">
    {#each liste as [touches, effet] (touches)}<div class="p-ligne"><dt class="p-grow">{effet}</dt><dd><kbd>{touches}</kbd></dd></div>{/each}
  </dl>
</section>

<style>
  dl { margin: 0; }
  dt { font-size: 14.5px; }
  dd { margin: 0; }
  @media (hover: none) { .raccourcis { display: none; } }
</style>
