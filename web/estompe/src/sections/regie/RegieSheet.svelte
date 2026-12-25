<script lang="ts">
  import { Icon, Loader, EtatVide, ChampRecherche, Segments, Bouton, Alerte } from '@plbls/ui-svelte'
  import { DELAI_RECHERCHE, RechercheVive } from '../../lib/recherche.svelte'
  import { notify } from '../../lib/ui'
  import { LIBRARIES, regieApi, sheetGroups, sheetText, sheetTitle, type LibraryKey, type LibraryTitle, type Sheet } from './regie'

  let service = $state<LibraryKey>('radarr')
  let query = $state('')
  let sheet = $state<Sheet | null>(null)
  let loading = $state(false)
  let group = $state('')
  const vive = new RechercheVive(async (q) => (await regieApi.library(service, q)).items)

  const groups = $derived(sheet ? sheetGroups(sheet) : [])
  const text = $derived(sheet ? sheetText(sheet, group) : '')
  const placeholder = $derived(service === 'radarr' ? 'Titre du film' : service === 'sonarr' ? 'Titre de la série' : 'Album ou artiste')

  function choose(s: LibraryKey) {
    service = s
    vive.vider()
    sheet = null
    query = ''
  }

  function chercher(q: string) {
    sheet = null
    void vive.lancer(q)
  }

  async function open(t: LibraryTitle) {
    loading = true
    group = ''
    try {
      sheet = await regieApi.sheet(service, t.id)
      const g = sheetGroups(sheet)
      if (g.length > 1) group = g[0]
    } catch (err) { notify.error(err, 'La fiche est indisponible') } finally { loading = false }
  }

  const copy = () => navigator.clipboard.writeText(text).then(() => notify.ok('Fiche copiée.')).catch((e) => notify.error(e, 'Copie impossible'))
</script>

<div class="film-page">
  <div class="film-filters">
    <h2 class="v-titre film-filters-title">Fiche technique</h2>
    <Segments label="Bibliothèque" valeur={service} onchange={(v) => choose(v)} options={LIBRARIES.map((l) => ({ valeur: l.key, label: l.label }))} />
  </div>
  <p class="v-note rg-aide">Cherche un titre de la bibliothèque : sa fiche (fichier, vidéo, audio, sous-titres, liens) se copie telle quelle dans le formulaire d’un tracker.</p>

  <form class="film-filters" onsubmit={(e) => { e.preventDefault(); void vive.premier(query, open) }}>
    <ChampRecherche class="film-search" label="Chercher dans la bibliothèque" {placeholder} maxlength={80} delai={DELAI_RECHERCHE} onrecherche={chercher} bind:valeur={query} />
  </form>

  {#if loading || (vive.enCours && !vive.resultats)}
    <Loader />
  {:else if sheet}
    <section class="film-section">
      <div class="film-section-head">
        <h2 class="v-titre rg-wrap">{sheetTitle(sheet)}</h2>
        <Bouton variante="contour" compact onclick={() => (sheet = null)}>Retour aux résultats</Bouton>
        <Bouton compact onclick={() => void copy()}><Icon name="copie" size={14} /> Copier</Bouton>
      </div>
      {#if groups.length > 1}
        <label class="rg-saison"><span class="v-note">Fichiers</span>
          <select class="plbls-select" bind:value={group}>
            <option value="">Toutes les saisons</option>
            {#each groups as g (g)}<option value={g}>{g}</option>{/each}
          </select>
        </label>
      {/if}
      <pre class="v-well rg-fiche" aria-label="Fiche technique">{text}</pre>
    </section>
  {:else if vive.erreur}
    <Alerte ton="danger">{vive.erreur}{#snippet action()}<Bouton variante="contour" compact onclick={() => void vive.lancer(query)}>Réessayer</Bouton>{/snippet}</Alerte>
  {:else if vive.resultats}
    {#if !vive.resultats.length}
      <EtatVide icone="cherche">Aucun titre de ce nom dans la bibliothèque.</EtatVide>
    {:else}
      <ul class="rg-list">
        {#each vive.resultats as t (t.id)}
          <li><button class="rg-resultat" onclick={() => void open(t)}><span class="grow rg-body"><strong class="rg-wrap">{t.title}{t.year ? ` (${t.year})` : ''}</strong>{#if t.detail}<span class="v-note">{t.detail}</span>{/if}</span><Icon name="droite" size={16} /></button></li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>

<style>
  .rg-aide { margin: 0; }
  .rg-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--espace-2); }
  .rg-resultat { display: flex; align-items: center; gap: var(--espace-2); width: 100%; padding: var(--espace-2) var(--espace-3); border: 0; border-radius: var(--r); background: var(--surface); box-shadow: var(--o1); color: inherit; font: inherit; text-align: left; cursor: pointer; }
  .rg-resultat:focus-visible { outline: none; box-shadow: var(--anneau-in); }
  .rg-body { display: flex; flex-direction: column; min-width: 0; }
  .rg-body .v-note { margin: 0; }
  .rg-wrap { overflow-wrap: anywhere; }
  .rg-saison { display: flex; align-items: center; gap: var(--espace-2); }
  .rg-fiche { margin: 0; font-family: var(--f-mono); font-size: 13px; line-height: 1.6; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
</style>
