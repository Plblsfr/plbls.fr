<script lang="ts">
  import { Attente, Icon, Bouton, Etiquette } from '@plbls/ui-svelte'
  import { tick, untrack } from 'svelte'
  import { garderPlace } from '../../socle/lib/place.svelte'
  import { Lecture } from '../../socle/lib/lecture.svelte'
  import { CARBURANTS } from './feuille'
  import VehiculeForm from './VehiculeForm.svelte'
  import { voyages } from './voyages.svelte'

  let choisi = $state<string>('')
  let grille = $state<HTMLElement>()

  const lecture = new Lecture(async () => { await voyages.chargerVehicules(); return true }, 'Impossible de lire tes véhicules pour le moment.')
  $effect(() => { untrack(() => void lecture.lire()) })

  $effect(() => { if (!choisi && voyages.vehicules.length) choisi = voyages.vehicules[0].id })
  const vehicule = $derived(voyages.vehicules.find((v) => v.id === choisi) ?? null)

  async function ouvrir(id: string) {
    choisi = id
    await tick()
    const fiche = grille?.querySelector('form')
    fiche?.scrollIntoView({ block: 'nearest' })
    if (id === 'nouveau') fiche?.querySelector('input')?.focus({ preventScroll: true })
  }
</script>

<div class="voy-page" use:garderPlace>
  <div class="voy-page-col">
    <p class="voy-intro">La consommation et le carburant servent au coût d’essence ; l’autonomie, aux pleins conseillés ; la classe, au tarif du péage.</p>
    {#if !lecture.data}
      <Attente erreur={lecture.erreur} reessayer={lecture.lire} texte="Lecture de tes véhicules…" />
    {:else}
    <div class="voy-vehicules" bind:this={grille}>
      <div class="voy-vehicules-liste">
        {#each voyages.vehicules as v (v.id)}
          <button type="button" class="voy-vehicule" aria-pressed={choisi === v.id} onclick={() => void ouvrir(v.id)}>
            <Icon name="voiture" size={28} />
            <span class="voy-vehicule-texte">
              <span class="voy-vehicule-nom">{v.nom}{#if voyages.vehiculeDefaut === v.id}<Etiquette>par défaut</Etiquette>{/if}</span>
              <span class="voy-lab">{CARBURANTS[v.carburant]} · {String(v.conso_l_100).replace('.', ',')} L/100 · {v.autonomie_km} km d’autonomie{v.classe_peage > 1 ? ` · classe ${v.classe_peage}` : ''}</span>
            </span>
          </button>
        {/each}
        <Bouton variante="contour" onclick={() => void ouvrir('nouveau')}><Icon name="plus" size={16} />Ajouter un véhicule</Bouton>
      </div>
      {#if vehicule || choisi === 'nouveau'}
        {#key choisi}<VehiculeForm class="voy-surface voy-vehicule-page" {vehicule} titre={vehicule?.nom ?? 'Nouveau véhicule'} onenregistre={(v) => (choisi = v.id)} onsupprime={() => (choisi = '')} />{/key}
      {:else}
        <p class="v-note">Ajoute un véhicule pour estimer le carburant et les pleins.</p>
      {/if}
    </div>
    {/if}
  </div>
</div>
