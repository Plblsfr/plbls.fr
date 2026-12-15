<script lang="ts">
  import { Bouton, Icon, Progression } from '@plbls/ui-svelte'
  import { taille } from './ia'
  import { ia } from './ia.svelte'

  let { prefixe = '' }: { prefixe?: string } = $props()
  const travaux = $derived(ia.travaux.filter((t) => t.id.startsWith(prefixe)))
</script>

{#each travaux as t (t.id)}
  <div class="v-alert ia-travail" role="status">
    <Icon name="telecharge" size={18} />
    <div class="grow">
      <div class="ia-travail-t"><span class="v-ell">{t.libelle}</span><span class="v-mono v-mute">{taille(t.recu)}{t.total ? ` / ${taille(t.total)}` : ''}</span></div>
      <Progression valeur={t.recu} max={t.total ?? 1} indetermine={!t.total} />
    </div>
    <Bouton variante="contour" compact onclick={() => ia.annuler(t.id)}>Annuler</Bouton>
  </div>
{/each}

<style>
  .ia-travail { align-items: center; }
  .ia-travail-t { display: flex; gap: 8px; justify-content: space-between; margin-bottom: 6px; min-width: 0; }
</style>
