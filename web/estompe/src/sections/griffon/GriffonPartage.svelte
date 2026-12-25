<script lang="ts">
  import { Attente, Modal, Icon, Alerte, BoutonIcone, Bouton } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { notify } from '../../lib/ui'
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

  async function retirer(p: { id: string; email: string; role: 'read' | 'write' }) {
    erreur = (await griffon.retirerPartage(p.id)) ?? ''
    if (!erreur) notify.annulable(`${p.email} n’a plus accès.`, async () => { const e = await griffon.partager(genre, id, p.email, p.role); if (e) notify.fail(e) })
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
      <Bouton type="submit" disabled={!valide || occupe}><Icon name="plus" size={16} />Partager</Bouton>
    </div>
  </form>
  {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
  {#if !griffon.partages}
    <Attente texte="Lecture des partages…" erreur={griffon.erreurPartages} reessayer={() => griffon.chargerPartages()} />
  {:else if donnes.length}
    <ul class="grf-partages" aria-label="Personnes ayant accès">
      {#each donnes as p (p.id)}
        <li class="grf-partage">
          <span class="grow v-ell">{p.email}</span>
          <select class="plbls-select" aria-label="Droit de {p.email}" value={p.role} onchange={(e) => void changer(p.email, e.currentTarget.value as 'read' | 'write')}>
            <option value="read">Lecture</option>
            <option value="write">Écriture</option>
          </select>
          <BoutonIcone icone="x" label="Retirer l’accès de {p.email}" titre="Retirer l’accès" tailleIcone={16} onclick={() => void retirer(p)} />
        </li>
      {/each}
    </ul>
  {:else}
    <p class="v-note">Pas encore partagé.</p>
  {/if}
  <div class="grf-actions"><Bouton variante="contour" onclick={onclose}>Fermer</Bouton></div>
</Modal>
