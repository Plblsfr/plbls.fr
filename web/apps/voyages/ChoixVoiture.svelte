<script lang="ts">
  import { Bouton, Icon } from '@plbls/ui-svelte'
  import { CARBURANTS } from './feuille'
  import VehiculeForm from './VehiculeForm.svelte'
  import { voyages } from './voyages.svelte'

  let { onchoix }: { onchoix: (id: string) => unknown } = $props()

  let nouveau = $state(!voyages.vehicules.length)
</script>

{#if nouveau}
  <VehiculeForm onenregistre={(v) => onchoix(v.id)} />
{:else}
  <div class="voy-vehicules-liste">
    {#each voyages.vehicules as v (v.id)}
      <button type="button" class="voy-vehicule" onclick={() => onchoix(v.id)}>
        <Icon name="voiture" size={28} />
        <span class="voy-vehicule-texte"><span class="voy-vehicule-nom">{v.nom}</span><span class="voy-lab">{CARBURANTS[v.carburant]} · {String(v.conso_l_100).replace('.', ',')} L/100</span></span>
      </button>
    {/each}
    <Bouton variante="contour" onclick={() => (nouveau = true)}><Icon name="plus" size={16} />Ajouter un véhicule</Bouton>
  </div>
{/if}
