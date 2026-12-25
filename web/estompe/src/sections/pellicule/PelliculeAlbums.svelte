<script lang="ts">
  import { Alerte, Bouton, EtatVide, Loader, pluriel, saisir } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { completerEntete } from '../../lib/entete.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { notify } from '../../lib/ui'
  import type { Album, Media } from './api'
  import PelliculeImage from './PelliculeImage.svelte'
  import { pellicule } from './pellicule.svelte'

  onMount(() => { void pellicule.chargerAlbums() })

  const miens = $derived((pellicule.albums ?? []).filter((a) => a.role === 'owner'))
  const recus = $derived((pellicule.albums ?? []).filter((a) => a.role !== 'owner'))
  const couverture = (a: Album) => (a.cover_id ? ({ id: a.cover_id, rotation: 0, thumbnail: true, preview: true } as Media) : null)

  completerEntete(() => ({ action }))

  async function nouveau() {
    const nom = (await saisir({ titre: 'Nouvel album', action: 'Créer', saisie: { label: 'Nom de l’album' } }))?.trim()
    if (!nom) return
    try { router.go(hrefs.pellicule('album', (await pellicule.creerAlbum(nom)).id)) } catch (e) { notify.error(e, 'Impossible de créer l’album.') }
  }
</script>

{#snippet action()}<Bouton icone="plus" onclick={nouveau}>Nouvel album</Bouton>{/snippet}
{#snippet liste(albums: Album[])}
  <ul class="pel-albums">
    {#each albums as a (a.id)}
      {@const c = couverture(a)}
      <li>
        <a class="pel-album" href={hrefs.pellicule('album', a.id)}>
          <span class="pel-album-couv">{#if c}<PelliculeImage media={c} />{/if}</span>
          <strong class="v-ell">{a.name}</strong>
          <small>{pluriel(a.count, 'élément')}{a.role === 'read' ? ' · lecture' : a.role === 'add' ? ' · ajout de photos' : ''}</small>
        </a>
      </li>
    {/each}
  </ul>
{/snippet}

<section class="pel-page">
  {#if pellicule.erreurAlbums}
    <Alerte ton="danger">{pellicule.erreurAlbums}{#snippet action()}<Bouton variante="lien" compact onclick={() => pellicule.chargerAlbums()}>Réessayer</Bouton>{/snippet}</Alerte>
  {:else if !pellicule.albums}
    <Loader text="Chargement des albums" />
  {:else}
    <h2 class="pel-sous-titre">Mes albums</h2>
    {#if miens.length}{@render liste(miens)}{:else}<EtatVide discret>Aucun album. Choisis des photos puis « Ajouter à un album », ou crée-en un.</EtatVide>{/if}
    {#if recus.length}<h2 class="pel-sous-titre">Partagés avec moi</h2>{@render liste(recus)}{/if}
  {/if}
</section>
