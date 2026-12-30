<script lang="ts">
  import { Attente, Icon, confirmer, EtatVide, Segments, Bouton } from '@plbls/ui-svelte'
  import { entracteApi } from './api'
  import { messageOf, notify } from '../../socle/lib/ui'
  import { router } from '../../socle/lib/route.svelte'
  import ArrRaisons from './ArrRaisons.svelte'
  import { episodeCode, serviceName, since, splitMissing, titleLabel, type ArrError, type ArrMissing, type ArrService, type ReleaseTarget } from './arr'

  let { onsheet, onreleases }: { onsheet: (service: ArrService, id: number) => void; onreleases: (t: ReleaseTarget) => void } = $props()

  let items = $state<ArrMissing[] | null>(null)
  let totals = $state<Partial<Record<ArrService, number>>>({})
  let errors = $state<ArrError[]>([])
  const type = $derived(router.parametre('type') as '' | ArrService)
  let busy = $state('')
  let panne = $state('')

  const parts = $derived(splitMissing(items ?? []))
  const total = (s: ArrService) => totals[s] ?? 0
  const recherche = (m: ArrMissing) => `dernière recherche : ${since(m.last_search)}`

  async function load() {
    try {
      const r = await entracteApi.arrMissing()
      items = r.items
      totals = r.totals
      errors = r.errors
      panne = ''
    } catch (e) { panne = messageOf(e, 'Impossible de lire les titres manquants pour le moment.') }
  }
  $effect(() => { void load() })

  async function search(cle: string, service: ArrService, corps: Parameters<typeof entracteApi.arrSearch>[1], quoi: string) {
    busy = cle
    try { await entracteApi.arrSearch(service, corps); notify.ok(`Recherche lancée : ${quoi}.`) } catch (e) { notify.error(e, 'La recherche n’a pas pu être lancée') } finally { busy = '' }
  }

  async function searchAll() {
    if (!(await confirmer({ titre: 'Tout rechercher', message: 'Radarr et Sonarr cherchent chaque titre surveillé sans fichier et téléchargent ce que leurs profils acceptent. Cela peut prendre du temps.', action: 'Lancer la recherche' }))) return
    busy = 'tout'
    try {
      for (const s of ['radarr', 'sonarr'] as const) if ((!type || type === s) && total(s) > 0) await entracteApi.arrSearch(s, { missing: true })
      notify.ok('Recherche de tous les manquants lancée.')
    } catch (e) { notify.error(e, 'La recherche n’a pas pu être lancée') } finally { busy = '' }
  }
</script>

<section class="film-section">
  <div class="film-filters">
    <div class="grow adm-body"><h2 class="v-titre film-filters-title">Manquants</h2><span class="v-note">Titres surveillés, déjà sortis, sans fichier.</span></div>
    <Segments class="adm-filtres" label="Type" valeur={type} onchange={(v) => router.regler({ type: v })} options={[{ valeur: '', label: 'Tout', compte: total('radarr') + total('sonarr') }, { valeur: 'radarr', label: 'Films', compte: total('radarr') }, { valeur: 'sonarr', label: 'Épisodes', compte: total('sonarr') }]} />
    <Bouton variante="contour" compact disabled={!!busy || !items?.length} onclick={() => void searchAll()}><Icon name="cherche" size={14} /> Tout rechercher</Bouton>
  </div>
  {#each errors as e (e.service)}<div class="v-note adm-err" role="alert"><Icon name="alerte" size={14} /> <ArrRaisons messages={[e.message]} service={e.service} defaut="{serviceName(e.service)} ne répond pas." /></div>{/each}

  {#if !items}
    <Attente erreur={panne} reessayer={load} texte="Lecture des titres manquants…" />
  {:else if !items.length}
    <EtatVide icone="ok">Rien ne manque.</EtatVide>
  {:else}
    {#if type !== 'sonarr' && parts.movies.length}
      <h3 class="v-eyebrow">Films · {total('radarr')}</h3>
      <ul class="adm-list">
        {#each parts.movies as m (m.title_id)}
          <li class="adm-item">
            <span class="grow adm-body"><strong>{titleLabel(m)}</strong><span class="v-note">{recherche(m)}</span></span>
            <span class="adm-choix">
              <Bouton variante="contour" compact disabled={busy === `r${m.title_id}`} onclick={() => void search(`r${m.title_id}`, 'radarr', { title: m.title_id! }, m.title ?? 'film')}>Rechercher</Bouton>
              <Bouton variante="contour" compact onclick={() => onreleases({ service: 'radarr', title: m.title_id!, label: titleLabel(m) })}>Choisir une version…</Bouton>
              <Bouton variante="contour" compact aria-label={`Gérer ${m.title ?? 'ce film'}`} onclick={() => onsheet('radarr', m.title_id!)}>Gérer</Bouton>
            </span>
          </li>
        {/each}
      </ul>
    {/if}
    {#if type !== 'radarr' && parts.groups.length}
      <h3 class="v-eyebrow">Séries · {total('sonarr')} épisode{total('sonarr') > 1 ? 's' : ''}</h3>
      <ul class="adm-list">
        {#each parts.groups as g (g.key)}
          <li class="adm-item adm-pile">
            <div class="adm-ligne">
              <span class="grow adm-body"><strong>{g.title} · Saison {g.season}</strong><span class="v-note">{g.episodes.length} épisode{g.episodes.length > 1 ? 's' : ''} manquant{g.episodes.length > 1 ? 's' : ''}</span></span>
              <span class="adm-choix">
                <Bouton variante="contour" compact disabled={busy === g.key} onclick={() => void search(g.key, 'sonarr', { title: g.title_id, season: g.season }, `${g.title}, saison ${g.season}`)}>Rechercher la saison</Bouton>
                <Bouton variante="contour" compact onclick={() => onreleases({ service: 'sonarr', title: g.title_id, season: g.season, label: `${g.title} · Saison ${g.season}` })}>Choisir une version…</Bouton>
                <Bouton variante="contour" compact aria-label={`Gérer ${g.title}`} onclick={() => onsheet('sonarr', g.title_id)}>Gérer</Bouton>
              </span>
            </div>
            <ul class="adm-sous">
              {#each g.episodes as m (m.episode?.id)}
                {@const code = episodeCode(m.episode)}
                <li>
                  <span class="adm-code">{code}</span>
                  <span class="grow adm-body"><span>{m.episode?.title ?? ''}</span><span class="v-note">{recherche(m)}</span></span>
                  {#if m.episode?.id}
                    <span class="adm-choix">
                      <Bouton variante="contour" compact disabled={busy === `e${m.episode.id}`} aria-label={`Rechercher ${code}`} onclick={() => void search(`e${m.episode!.id}`, 'sonarr', { episodes: [m.episode!.id!] }, `${g.title} ${code}`)}>Rechercher</Bouton>
                      <Bouton variante="contour" compact aria-label={`Choisir une version pour ${code}`} onclick={() => onreleases({ service: 'sonarr', episode: m.episode!.id!, label: `${g.title} · ${code}` })}>Choisir…</Bouton>
                    </span>
                  {/if}
                </li>
              {/each}
            </ul>
          </li>
        {/each}
      </ul>
    {/if}
    {#if items.length < total('radarr') + total('sonarr')}<p class="v-note">{items.length} affichés sur {total('radarr') + total('sonarr')} : les plus récents d’abord.</p>{/if}
  {/if}
</section>
