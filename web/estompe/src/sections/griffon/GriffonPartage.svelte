<script lang="ts">
  import { onMount } from 'svelte'
  import Modal from '../../components/Modal.svelte'
  import Icon from '../../components/Icon.svelte'
  import Loader from '../../components/Loader.svelte'
  import { griffon } from './griffon.svelte'

  let { genre, id, onclose }: { genre: 'note' | 'folder'; id: string; onclose: () => void } = $props()

  let email = $state('')
  let role = $state<'read' | 'write'>('read')
  let erreur = $state('')
  let occupe = $state(false)

  const nom = $derived(genre === 'note' ? (griffon.notes[id]?.title || 'Sans titre') : (griffon.dossiers[id]?.name ?? ''))
  const donnes = $derived((griffon.partages?.given ?? []).filter((p) => p.kind === genre && p.target_id === id))
  const valide = $derived(/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.trim()))

  onMount(() => { void griffon.chargerPartages() })

  async function ajouter() {
    if (!valide || occupe) return
    occupe = true
    erreur = (await griffon.partager(genre, id, email.trim().toLowerCase(), role)) ?? ''
    occupe = false
    if (!erreur) email = ''
  }

  async function changer(adresse: string, r: 'read' | 'write') {
    erreur = (await griffon.partager(genre, id, adresse, r)) ?? ''
  }

  async function retirer(p: string) {
    erreur = (await griffon.retirerPartage(p)) ?? ''
  }
</script>

<Modal title="Partager « {nom} »" {onclose}>
  <form class="grf-formulaire" onsubmit={(e) => { e.preventDefault(); void ajouter() }}>
    <p class="v-note">{genre === 'folder' ? 'Le dossier, ses sous-dossiers et leurs notes seront visibles par cette personne.' : 'Seule cette note sera visible par cette personne.'} Elle la retrouve dans « Partagées ».</p>
    <div class="grf-ligne-form">
      <input class="plbls-input grow" type="email" autocomplete="email" placeholder="adresse@exemple.fr" aria-label="Adresse e-mail" bind:value={email} />
      <select class="plbls-select" aria-label="Droit" bind:value={role}>
        <option value="read">Lecture</option>
        <option value="write">Écriture</option>
      </select>
      <button class="plbls-button" type="submit" disabled={!valide || occupe}><Icon name="plus" size={16} />Partager</button>
    </div>
  </form>
  {#if erreur || griffon.erreurPartages}<div class="plbls-alert plbls-alert--erreur" role="alert"><p class="plbls-alert__corps">{erreur || griffon.erreurPartages}</p></div>{/if}
  {#if !griffon.partages && !griffon.erreurPartages}
    <Loader />
  {:else if donnes.length}
    <ul class="grf-partages" aria-label="Personnes ayant accès">
      {#each donnes as p (p.id)}
        <li class="grf-partage">
          <span class="grow truncate">{p.email}</span>
          <select class="plbls-select" aria-label="Droit de {p.email}" value={p.role} onchange={(e) => void changer(p.email, e.currentTarget.value as 'read' | 'write')}>
            <option value="read">Lecture</option>
            <option value="write">Écriture</option>
          </select>
          <button class="ib" type="button" aria-label="Retirer l’accès de {p.email}" title="Retirer l’accès" onclick={() => void retirer(p.id)}><Icon name="x" size={16} /></button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="v-note">Pas encore partagé.</p>
  {/if}
  <div class="grf-actions"><button type="button" class="plbls-button plbls-button--contour" onclick={onclose}>Fermer</button></div>
</Modal>
