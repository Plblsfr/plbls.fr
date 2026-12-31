<script lang="ts">
  import { Attente, Modal, Icon, Alerte, Bouton } from '@plbls/ui-svelte'
  import { entracteApi } from './api'
  import { messageOf } from '$socle/lib/ui'
  import { titleOf, type ArrTitle } from './arr'
  import type { EntracteRequest } from '$apps/entracte/entracte'
  import { changedChoice, freeSpace, initialChoice, type SendChoice, type SendOptions } from './entracte'

  let { request, onclose, ondone }: { request: EntracteRequest; onclose: () => void; ondone: (r: EntracteRequest) => void } = $props()

  let options = $state<SendOptions | null>(null)
  let choice = $state<SendChoice | null>(null)
  let existing = $state<ArrTitle | null>(null)
  let initial: SendChoice | null = null
  let unavailable = $state('')
  let panne = $state('')
  let error = $state('')
  let busy = $state(false)

  const avecFichiers = $derived(!!existing && (existing.has_file || !!existing.episode_files))
  const service = $derived(request.kind === 'movie' ? 'Radarr' : 'Sonarr')

  async function lire() {
    try {
      const [o, titres] = await Promise.all([entracteApi.sendOptions(request.kind), entracteApi.arrTitles().catch(() => null)])
      existing = titleOf(request, titres?.items ?? [])
      options = o
      initial = initialChoice(o, existing)
      choice = initialChoice(o, existing)
      if (!choice) unavailable = `${service} ne déclare aucun emplacement ou aucun profil de qualité.`
      panne = ''
    } catch (e) { panne = messageOf(e, `Les réglages de ${service} ne répondent pas.`) }
  }
  $effect(() => { void lire() })

  const toggleTag = (id: number) => { if (choice) choice.tags = choice.tags.includes(id) ? choice.tags.filter((t) => t !== id) : [...choice.tags, id] }

  async function send() {
    busy = true
    error = ''
    try {
      ondone(await entracteApi.accept(request.id, changedChoice(initial, choice)))
      onclose()
    } catch (e) {
      error = messageOf(e, 'La demande n’a pas pu être acceptée.')
    } finally {
      busy = false
    }
  }
</script>

<Modal title="Accepter « {request.title} »" {onclose}>
  <form class="acc" onsubmit={(e) => { e.preventDefault(); void send() }}>
    {#if unavailable}
      <Alerte ton="danger">{unavailable} La demande peut être envoyée avec les réglages habituels de {service}.</Alerte>
    {:else if !options || !choice}
      <Attente erreur={panne && `${panne} Tu peux aussi accepter tout de suite, avec les réglages habituels de ${service}.`} reessayer={lire} texte="Lecture des réglages…" />
    {:else}
      <p class="v-note">{existing ? `Ce titre est déjà dans ${service} : voici ses réglages actuels. Ceux que tu modifies ici lui sont appliqués.` : `Réglages repris de ${service} : ceux que ses titres utilisent déjà le plus. Modifie-les pour ce titre si besoin.`}</p>
      {#if avecFichiers}
        <Alerte ton="info">Emplacement{existing?.folder ? ` : ${existing.folder}` : ''}. Ce titre a déjà des fichiers : son emplacement ne se change que dans {service}.</Alerte>
      {:else}
        <label class="acc-field"><span>Emplacement</span>
          <select class="plbls-select" bind:value={choice.folder}>
            {#each options.folders as f (f.path)}<option value={f.path}>{f.path}{freeSpace(f.free) ? ` · ${freeSpace(f.free)}` : ''}</option>{/each}
          </select>
        </label>
      {/if}
      <label class="acc-field"><span>Profil de qualité</span>
        <select class="plbls-select" bind:value={choice.profile}>
          {#each options.profiles as p (p.id)}<option value={p.id}>{p.name || `Profil ${p.id}`}</option>{/each}
        </select>
      </label>
      {#if options.tags.length}
        <fieldset class="acc-tags">
          <legend>Tags</legend>
          {#each options.tags as t (t.id)}
            <label class="acc-tag"><input type="checkbox" checked={choice.tags.includes(t.id)} onchange={() => toggleTag(t.id)} /> {t.label || `Tag ${t.id}`}</label>
          {/each}
        </fieldset>
        <p class="v-note">Dans {service}, un indexeur ou un client de téléchargement qui porte des tags ne sert qu’aux titres qui en partagent un.</p>
      {/if}
    {/if}
    {#if error}<Alerte ton="danger">{error}</Alerte>{/if}
    <div class="v-actions">
      <Bouton variante="contour" onclick={onclose}>Annuler</Bouton>
      <Bouton type="submit" disabled={busy || (!choice && !unavailable && !panne)}><Icon name="envoi" size={16} /> Accepter et envoyer à {service}</Bouton>
    </div>
  </form>
</Modal>

<style>
  .acc { display: flex; flex-direction: column; gap: var(--espace-3); }
  .acc-field { display: flex; flex-direction: column; gap: var(--espace-1); }
  .acc-field > span, .acc-tags legend { font-size: 13px; font-weight: 600; }
  .acc-tags { margin: 0; padding: 0; border: 0; display: flex; flex-wrap: wrap; gap: var(--espace-1) var(--espace-3); }
  .acc-tags legend { padding: 0; margin-bottom: var(--espace-1); }
  .acc-tag { display: inline-flex; align-items: center; gap: var(--espace-1); min-height: 32px; }
</style>
