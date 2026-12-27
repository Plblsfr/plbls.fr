<script lang="ts">
  import { Icon, Modal } from '@plbls/ui-svelte'
  import { hrefs } from '../../lib/route.svelte'
  import FilmPoster from './FilmPoster.svelte'
  import { resumeAt, shortDuration, type FilmItem } from './films'

  let { item, onclose }: { item: FilmItem; onclose: () => void } = $props()

  const serie = $derived(item.kind === 'series')
  const faits = $derived([serie ? 'Série' : 'Film', item.year, !serie && item.duration ? shortDuration(item.duration) : ''].filter(Boolean).join(' · '))
</script>

<Modal title={item.title} {onclose}>
  <div class="apercu">
    {#if item.backdrop}<span class="apercu-art"><FilmPoster id={item.id} title={item.title} image type="fond" width={1280} /></span>{/if}
    <p class="v-mono v-mute">{faits}</p>
    {#if item.genres.length}<p class="v-note">{item.genres.join(', ')}</p>{/if}
    <p class="apercu-resume">{item.overview || 'Pas de résumé pour ce titre.'}</p>
  </div>
  {#snippet pied()}
    {#if serie}
      <a class="plbls-button" href={hrefs.films('item', item.id)}>Voir les épisodes</a>
    {:else}
      <a class="plbls-button plbls-button--contour" href={hrefs.films('item', item.id)}>Voir la fiche</a>
      <a class="plbls-button" href={hrefs.films('watch', item.id)}><Icon name="lecture" size={18} /> {resumeAt(item) > 0 ? 'Reprendre' : 'Regarder'}</a>
    {/if}
  {/snippet}
</Modal>

<style>
  .apercu { display: flex; flex-direction: column; gap: var(--espace-2); }
  .apercu p { margin: 0; }
  .apercu-art { display: block; aspect-ratio: 16 / 9; margin-bottom: var(--espace-2); overflow: hidden; border-radius: var(--r); }
  .apercu .apercu-resume { margin-top: var(--espace-2); line-height: 1.5; overflow-wrap: anywhere; }
  a { text-decoration: none; }
</style>
