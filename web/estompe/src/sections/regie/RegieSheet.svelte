<script lang="ts">
  import { Attente, Icon, EtatVide, ChampRecherche, Segments, Bouton } from '@plbls/ui-svelte'
  import { messageOf, notify } from '../../lib/ui'
  import { garderPlace } from '../../lib/place.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { LIBRARIES, regieApi, sheetGroups, sheetText, sheetTitle, type LibraryKey, type LibraryTitle, type Sheet } from './regie'

  const adresse = $derived(router.page.name === 'regie' ? router.page : { id: undefined, detail: undefined })
  const service = $derived<LibraryKey>(LIBRARIES.find((l) => l.key === adresse.id)?.key ?? 'radarr')
  const ouverte = $derived(Number(adresse.detail) || 0)
  const mot = $derived(router.parametre('q'))
  const href = (id?: number, q = mot) => hrefs.regie('sheet', service, id) + (q ? `?${new URLSearchParams({ q })}` : '')
  let query = $state('')
  let found = $state<LibraryTitle[] | null>(null)
  let searching = $state(false)
  let sheet = $state<Sheet | null>(null)
  let loading = $state(false)
  let group = $state('')
  let erreurMot = $state('')
  let erreurFiche = $state('')
  const erreur = $derived(ouverte ? erreurFiche : erreurMot)

  const groups = $derived(sheet ? sheetGroups(sheet) : [])
  const text = $derived(sheet ? sheetText(sheet, group) : '')
  const placeholder = $derived(service === 'radarr' ? 'Titre du film' : service === 'sonarr' ? 'Titre de la série' : 'Album ou artiste')

  let recherche = 0
  async function chercher(s: LibraryKey, q: string) {
    const tour = ++recherche
    query = q
    found = null
    erreurMot = ''
    searching = !!q
    if (!q) return
    try {
      const r = await regieApi.library(s, q)
      if (tour === recherche) found = r.items
    } catch (err) { if (tour === recherche) erreurMot = messageOf(err, 'La recherche ne répond pas.') } finally { if (tour === recherche) searching = false }
  }
  $effect(() => { void chercher(service, mot) })
  $effect(() => { void lire(service, ouverte) })

  function search(e: SubmitEvent) {
    e.preventDefault()
    const q = query.trim()
    if (!q) return
    if (q === mot && !ouverte) void chercher(service, q)
    else router.remplacer(href(undefined, q))
  }

  let lecture = 0
  async function lire(s: LibraryKey, id: number) {
    const tour = ++lecture
    sheet = null
    group = ''
    erreurFiche = ''
    loading = !!id
    if (!id) return
    try {
      const fiche = await regieApi.sheet(s, id)
      if (tour !== lecture) return
      sheet = fiche
      const g = sheetGroups(sheet)
      if (g.length > 1) group = g[0]
    } catch (err) { if (tour === lecture) erreurFiche = messageOf(err, 'Impossible de lire cette fiche pour le moment.') } finally { if (tour === lecture) loading = false }
  }

  const copy = () => navigator.clipboard.writeText(text).then(() => notify.ok('Fiche copiée.')).catch((e) => notify.error(e, 'Copie impossible'))
</script>

<div class="film-page" use:garderPlace>
  <div class="film-filters">
    <h2 class="v-titre film-filters-title">Fiche technique</h2>
    <Segments label="Bibliothèque" valeur={service} onchange={(v) => router.remplacer(hrefs.regie('sheet', v))} options={LIBRARIES.map((l) => ({ valeur: l.key, label: l.label }))} />
  </div>
  <p class="v-note rg-aide">Cherche un titre de la bibliothèque : sa fiche (fichier, vidéo, audio, sous-titres, liens) se copie telle quelle dans le formulaire d’un tracker.</p>

  <form class="film-filters" onsubmit={search}>
    <ChampRecherche class="film-search" label="Chercher dans la bibliothèque" {placeholder} maxlength={80} bind:valeur={query} />
    <Bouton type="submit" compact disabled={searching || !query.trim()}>Chercher</Bouton>
  </form>

  {#if (searching && !ouverte) || loading || erreur}
    <Attente {erreur} reessayer={() => (ouverte ? lire(service, ouverte) : chercher(service, mot))} texte={loading ? 'Lecture de la fiche…' : 'Recherche…'} />
  {:else if sheet}
    <section class="film-section">
      <div class="film-section-head">
        <h2 class="v-titre rg-wrap">{sheetTitle(sheet)}</h2>
        <Bouton variante="contour" compact onclick={() => router.remonter(href(), hrefs.regie('sheet'))}>Retour aux résultats</Bouton>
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
  {:else if found}
    {#if !found.length}
      <EtatVide icone="cherche">Aucun titre de ce nom dans la bibliothèque.</EtatVide>
    {:else}
      <ul class="rg-list">
        {#each found as t (t.id)}
          <li><button class="rg-resultat" onclick={() => router.go(href(t.id))}><span class="grow rg-body"><strong class="rg-wrap">{t.title}{t.year ? ` (${t.year})` : ''}</strong>{#if t.detail}<span class="v-note">{t.detail}</span>{/if}</span><Icon name="droite" size={16} /></button></li>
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
