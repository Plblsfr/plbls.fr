<script lang="ts">
  import { Attente, Modal, ChampRecherche, Segments } from '@plbls/ui-svelte'
  import { DELAI_RECHERCHE, RechercheVive } from '$plbls/lib/recherche.svelte'
  import { messageOf, notify } from '$plbls/lib/ui'
  import ArrRaisons from '$plbls/sections/entracte/ArrRaisons.svelte'
  import { LIBRARIES, bytes, regieApi, serviceName, type Deposit, type ImportProposal, type LibraryKey, type LibraryTitle } from './regie'

  let { deposit, onclose, ondone }: { deposit: Deposit; onclose: () => void; ondone: () => void } = $props()

  // svelte-ignore state_referenced_locally
  const saison = /(^|[^a-z0-9])s\d{2}(e\d{2})?([^a-z0-9]|$)/i.test(deposit.name)
  let service = $state<LibraryKey>(saison ? 'sonarr' : 'radarr')
  let auto = !saison
  let proposal = $state<ImportProposal | null>(null)
  let failed = $state('')
  let busy = $state(false)
  let query = $state('')
  const vive = new RechercheVive(async (q) => (await regieApi.library('radarr', q)).items)
  let chosen = $state<LibraryTitle | null>(null)
  let tour = 0

  const recognized = $derived(proposal?.items.filter((i) => i.recognized) ?? [])
  const count = $derived(chosen ? (proposal?.items.length ?? 0) : recognized.length)

  async function lire() {
    const t = ++tour
    try {
      const p = await regieApi.importProposal(deposit.id, service)
      if (t !== tour) return
      if (auto && service === 'radarr' && !p.items.some((i) => i.recognized)) {
        const series = await regieApi.importProposal(deposit.id, 'sonarr').catch(() => null)
        if (t !== tour) return
        if (series?.items.some((i) => i.recognized)) { auto = false; service = 'sonarr'; return }
      }
      auto = false
      proposal = p
      failed = ''
    } catch (e) { if (t === tour) failed = messageOf(e, `${serviceName(service)} ne répond pas pour le moment.`) }
  }

  $effect(() => {
    void service
    proposal = null
    failed = ''
    chosen = null
    vive.vider()
    query = ''
    void lire()
  })

  async function lancer() {
    busy = true
    try {
      const r = await regieApi.importDeposit(deposit.id, service, chosen?.id)
      notify.ok(`${r.files} fichier${r.files > 1 ? 's' : ''} confié${r.files > 1 ? 's' : ''} à ${serviceName(r.service)}, qui termine l’import.`)
      ondone()
      onclose()
    } catch (e) { notify.error(e, 'L’import n’a pas pu être lancé') } finally { busy = false }
  }
</script>

<Modal title="Importer « {deposit.name} »" wide {onclose}>
  <div class="rg-import">
    <Segments label="Bibliothèque" bind:valeur={service} options={LIBRARIES.map((l) => ({ valeur: l.key, label: l.label }))} />

    {#if !proposal}
      <Attente erreur={failed} reessayer={lire} texte="Recherche des titres…" />
    {:else if !proposal.items.length}
      <p class="v-note">{serviceName(service)} ne voit aucun fichier dans ce dépôt. Vérifie que {serviceName(service)} a accès au dossier des dépôts.</p>
    {:else}
      <ul class="rg-items">
        {#each proposal.items as i (i.path)}
          <li>
            <span class="grow rg-body">
              <span class="rg-wrap">{i.path}</span>
              {#if chosen}
                <span class="v-note">→ {chosen.title}{chosen.year ? ` (${chosen.year})` : ''}</span>
              {:else if i.recognized && i.title}
                <span class="v-note">→ {[i.title.title, i.title.detail].filter(Boolean).join(' · ')}</span>
              {:else}
                <span class="v-note rg-warn">Non reconnu</span>
                <ArrRaisons messages={i.reasons} {service} class="rg-warn" />
              {/if}
            </span>
            <span class="v-note">{bytes(i.size)}</span>
          </li>
        {/each}
      </ul>

      {#if service === 'radarr'}
        <form class="rg-cherche" onsubmit={(e) => { e.preventDefault(); void vive.premier(query, (t) => (chosen = t)) }}>
          <ChampRecherche class="film-search grow" label="Chercher un film de la bibliothèque" placeholder="Chercher un film" maxlength={80} delai={DELAI_RECHERCHE} onrecherche={(q) => void vive.lancer(q)} bind:valeur={query} />
          {#if chosen}<button type="button" class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => (chosen = null)}>Revenir à la proposition</button>{/if}
        </form>
        {#if vive.erreur || (vive.enCours && !vive.resultats)}
          <Attente erreur={vive.erreur} reessayer={() => vive.lancer(query)} texte="Recherche…" />
        {:else if vive.resultats}
          {#if !vive.resultats.length}
            <p class="v-note">Aucun film de ce nom dans Radarr. Un titre absent se demande d’abord dans Entracte.</p>
          {:else}
            <div class="rg-choix" role="group" aria-label="Films trouvés">
              {#each vive.resultats as t (t.id)}<button class="v-tag" class:encre={chosen?.id === t.id} aria-pressed={chosen?.id === t.id} onclick={() => (chosen = t)}>{t.title}{t.year ? ` (${t.year})` : ''}</button>{/each}
            </div>
          {/if}
        {/if}
      {:else if !recognized.length}
        <p class="v-note">Le titre doit déjà exister dans {serviceName(service)} pour recevoir ces fichiers.</p>
      {/if}
    {/if}

    <div class="v-actions">
      <button class="plbls-button plbls-button--contour" onclick={onclose}>Annuler</button>
      <button class="plbls-button" disabled={busy || !count} onclick={() => void lancer()}>{count ? `Importer ${count} fichier${count > 1 ? 's' : ''}` : 'Aucun fichier à importer'}</button>
    </div>
  </div>
</Modal>

<style>
  .rg-import { display: flex; flex-direction: column; gap: var(--espace-3); }
  .rg-import .v-note { margin: 0; }
  .rg-items { list-style: none; margin: 0; padding: 0; max-height: 36vh; overflow-y: auto; }
  .rg-items li { display: flex; align-items: center; gap: var(--espace-2); padding: var(--espace-1) 0; box-shadow: inset 0 -1px 0 var(--trait); }
  .rg-body { display: flex; flex-direction: column; min-width: 0; }
  .rg-wrap { overflow-wrap: anywhere; }
  .rg-cherche { display: flex; flex-wrap: wrap; align-items: center; gap: var(--espace-2); }
  .rg-choix { display: flex; flex-wrap: wrap; gap: var(--espace-1); }
  .rg-choix button { border: 0; cursor: pointer; font: inherit; font-size: 12px; height: max(26px, var(--cible)); }
  .rg-warn { color: var(--attention); }
</style>
