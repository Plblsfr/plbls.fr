<script lang="ts">
  import { Alerte, Bouton, Icon, Progression } from '@plbls/ui-svelte'
  import { direEchec } from './actions'
  import { etatInterrompu, taille } from './ia'
  import { ia } from './ia.svelte'

  let { prefixe = '', genre }: { prefixe?: string; genre?: string } = $props()
  const travaux = $derived(ia.travaux.filter((t) => t.id.startsWith(prefixe)))
  const interrompus = $derived(ia.interrompus.filter((i) => i.id.startsWith(prefixe) && (!genre || i.genre === genre)))
</script>

{#each travaux as t (t.id)}
  <div class="v-alert ia-travail" role="status">
    <Icon name="telecharge" size={18} />
    <div class="grow">
      <div class="ia-travail-t"><span>{t.libelle}</span><span class="v-note">{taille(t.recu)}{t.total ? ` sur ${taille(t.total)}` : ''}</span></div>
      <Progression label={t.libelle} valeur={t.recu} max={t.total ?? 1} indetermine={!t.total} />
    </div>
    <Bouton variante="contour" compact onclick={() => ia.annuler(t.id)}>Annuler</Bouton>
  </div>
{/each}
{#each interrompus as i (i.id)}
  <Alerte ton="attention" titre={i.libelle}>
    {etatInterrompu(i)}
    {#snippet action()}<span class="ia-travail-actions"><Bouton compact onclick={() => void ia.reprendre(i).catch(direEchec)}>Reprendre</Bouton><Bouton variante="contour" compact onclick={() => void ia.abandonner(i).catch(direEchec)}>Abandonner</Bouton></span>{/snippet}
  </Alerte>
{/each}

<style>
  .ia-travail { align-items: center; flex-wrap: wrap; }
  .ia-travail > .grow { min-width: min(200px, 100%); }
  .ia-travail-t { display: flex; flex-wrap: wrap; gap: 0 8px; justify-content: space-between; margin-bottom: 6px; min-width: 0; overflow-wrap: anywhere; }
  .ia-travail-actions { display: flex; flex-wrap: wrap; gap: 8px; }
</style>
