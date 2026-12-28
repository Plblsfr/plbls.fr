<script lang="ts">
  import { Bouton, Icon, Modal } from '@plbls/ui-svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import EntractePoster from './EntractePoster.svelte'
  import FilmPoster from './FilmPoster.svelte'
  import RequestForm from './RequestForm.svelte'
  import { cleCatalogue, demandeEnCours, stateLabel, type CatalogueItem, type EntracteRequest } from './entracte'
  import { resumeAt, shortDuration } from './films'

  let { item, onclose, ondemande }: { item: CatalogueItem; onclose: () => void; ondemande: (r: EntracteRequest) => void } = $props()

  let formulaire = $state(false)
  let faite = $state(false)
  const serie = $derived(item.kind === 'series')
  const faits = $derived([serie ? 'Série' : 'Film', item.year, !serie && item.duration ? shortDuration(item.duration) : ''].filter(Boolean).join(' · '))
  const enCours = $derived(demandeEnCours(item))
  const etat = $derived(item.present ? '' : enCours && item.request ? `${faite ? 'Demandé par toi' : 'Déjà demandé'} · ${stateLabel(item.request.state).toLowerCase()}` : 'Pas encore disponible')
  const demandable = $derived(!item.present && !faite && !!app.entracteMe?.permissions.request && item.tmdb_id != null)
</script>

<Modal title={item.title} {onclose}>
  <div class="apercu">
    {#if item.present && item.id && item.backdrop}<span class="apercu-art"><FilmPoster id={item.id} title={item.title} image type="fond" width={1280} /></span>
    {:else if !item.present && item.backdrop_url}<span class="apercu-art"><EntractePoster url="{item.backdrop_url}?w=1280" title={item.title} seed={cleCatalogue(item)} /></span>{/if}
    <p class="v-mono v-mute">{faits}</p>
    {#if item.genres?.length}<p class="v-note">{item.genres.join(', ')}</p>{/if}
    <p class="apercu-resume">{item.overview || 'Pas de résumé pour ce titre.'}</p>
    {#if etat}<p><span class="v-tag att">{etat}</span></p>{/if}
    {#if formulaire && item.tmdb_id != null}<RequestForm kind={serie ? 'series' : 'movie'} tmdbId={item.tmdb_id} title={item.title} onclose={() => (formulaire = false)} ondone={(r) => { faite = true; ondemande(r) }} />{/if}
  </div>
  {#snippet pied()}
    {#if item.present && item.id}
      {#if serie}
        <a class="plbls-button" href={hrefs.films('item', item.id)}>Voir les épisodes</a>
      {:else}
        <a class="plbls-button plbls-button--contour" href={hrefs.films('item', item.id)}>Voir la fiche</a>
        <a class="plbls-button" href={hrefs.films('watch', item.id)}><Icon name="lecture" size={18} /> {resumeAt({ progress: item.progress ?? null }) > 0 ? 'Reprendre' : 'Regarder'}</a>
      {/if}
    {:else if !formulaire}
      <Bouton variante="contour" onclick={onclose}>Fermer</Bouton>
      {#if demandable}<Bouton onclick={() => (formulaire = true)}><Icon name="envoi" size={16} /> {enCours ? 'Me prévenir aussi' : 'Demander'}</Bouton>{/if}
    {/if}
  {/snippet}
</Modal>

<style>
  .apercu { display: flex; flex-direction: column; gap: var(--espace-2); }
  .apercu p { margin: 0; }
  .apercu-art { display: block; aspect-ratio: 16 / 9; margin-bottom: var(--espace-2); overflow: hidden; border-radius: var(--r); }
  .apercu .apercu-resume { margin-block: var(--espace-2); line-height: 1.5; overflow-wrap: anywhere; }
  a { text-decoration: none; }
</style>
