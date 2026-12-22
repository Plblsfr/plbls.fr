<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import type { Editeur } from './editeur.svelte'

  let { ed }: { ed: Editeur } = $props()
</script>

<h2 class="pel-ed-sous"><Icon name="horloge" size={14} />Historique</h2>
<ol class="pel-ed-historique" reversed>
  {#each ed.passes.map((p, i) => ({ ...p, i })).reverse() as p (p.i)}
    <li><button type="button" aria-current={p.i === ed.position ? 'step' : undefined} onclick={() => ed.aller(p.i)}>{p.label}<small>{p.quand.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })}</small></button></li>
  {/each}
</ol>
