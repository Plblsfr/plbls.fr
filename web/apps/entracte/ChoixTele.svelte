<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { fermableParRetour } from '../../socle/lib/retour'
  import { ATTENTE_TELE_MS, type CastTele } from './films'

  let { teles, connexion, onchoisir, onfermer }: { teles: CastTele[]; connexion: boolean; onchoisir: (id: string) => void; onfermer: () => void } = $props()

  let choisie = $state<string | null>(null)
  let commencee = $state(false)
  let echec = $state(false)
  let longue = $state(false)
  let fermer = $state<HTMLButtonElement>()

  $effect(() => {
    if (connexion) commencee = true
    else if (commencee) { commencee = false; choisie = null; echec = true }
  })
  const choisir = (id: string) => { echec = false; choisie = id; onchoisir(id) }
  const nom = $derived(teles.find((t) => t.id === choisie)?.nom)
  const etat = $derived(
    nom ? `Connexion à ${nom}…`
      : echec ? 'La télé n’a pas répondu. Choisis-la de nouveau.'
        : teles.length ? 'Où veux-tu regarder ?'
          : longue ? 'Aucune télé pour l’instant. Vérifie qu’elle est allumée et sur le même Wi-Fi que ton téléphone.'
            : 'Recherche des télés sur ton Wi-Fi…')
  const echap = (e: KeyboardEvent) => {
    if (e.key !== 'Escape') return
    e.preventDefault()
    e.stopPropagation()
    onfermer()
  }
  onMount(() => {
    const avant = document.activeElement
    fermer?.focus()
    const t = setTimeout(() => (longue = true), ATTENTE_TELE_MS)
    const oublier = fermableParRetour(() => onfermer())
    return () => { clearTimeout(t); oublier(); if (avant instanceof HTMLElement) avant.focus() }
  })
</script>

<svelte:window onkeydowncapture={echap} />
<button class="film-tracks-voile" tabindex="-1" aria-label="Fermer le choix de la télé" onclick={onfermer}></button>
<section class="film-tracks-panel film-teles" aria-label="Diffuser sur une télé">
  <div class="film-tracks-tete">
    <strong>Diffuser sur une télé</strong>
    <button class="lecteur-btn" aria-label="Fermer" bind:this={fermer} onclick={onfermer}><Icon name="x" size={20} /></button>
  </div>
  <div class={['film-teles-onde', teles.length && 'trouve']} aria-hidden="true"><i></i><i></i><i></i><Icon name="tele" size={30} /></div>
  <p class="film-teles-etat" role="status">{etat}</p>
  <div class="film-tracks-corps">
    {#each teles as t (t.id)}
      <button class="film-tele" disabled={!!nom} aria-busy={t.id === choisie} onclick={() => choisir(t.id)}>
        <Icon name="tele" size={22} />
        <span><strong class="v-ell">{t.nom}</strong>{#if t.modele}<small class="v-ell">{t.modele}</small>{/if}</span>
      </button>
    {/each}
  </div>
</section>
