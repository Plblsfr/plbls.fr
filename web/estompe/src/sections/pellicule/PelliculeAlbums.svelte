<script lang="ts">
  import { Alerte, Bouton, EtatVide, Loader, pluriel, saisir } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import PersonneCompte from '../../components/PersonneCompte.svelte'
  import { enumerer } from '../../lib/format'
  import { hrefs, router } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import { notify } from '../../lib/ui'
  import type { Album, Media } from './api'
  import PelliculeImage from './PelliculeImage.svelte'
  import { pellicule } from './pellicule.svelte'

  onMount(() => { void pellicule.chargerAlbums() })

  const miens = $derived((pellicule.albums ?? []).filter((a) => a.role === 'owner'))
  const recus = $derived((pellicule.albums ?? []).filter((a) => a.role !== 'owner'))
  const couverture = (a: Album) => (a.cover_id ? ({ id: a.cover_id, rotation: 0, thumbnail: true, preview: true } as Media) : null)

  async function nouveau() {
    const nom = (await saisir({ titre: 'Nouvel album', action: 'Créer', saisie: { label: 'Nom de l’album' } }))?.trim()
    if (!nom) return
    try { router.go(hrefs.pellicule('album', (await pellicule.creerAlbum(nom)).id)) } catch (e) { notify.error(e, 'Impossible de créer l’album.') }
  }
</script>

{#snippet liste(albums: Album[])}
  <ul class="pel-albums">
    {#each albums as a (a.id)}
      {@const c = couverture(a)}
      <li>
        <a class="pel-album" href={hrefs.pellicule('album', a.id)}>
          <span class="pel-album-couv">{#if c}<PelliculeImage media={c} />{/if}</span>
          <strong class="v-ell">{a.name}</strong>
          <small>{pluriel(a.count, 'élément')}</small>
          {#if a.role !== 'owner'}<small class="pel-album-gens">de <PersonneCompte sub={a.owner} nom={a.owner_name || 'quelqu’un'} /></small>
          {:else if a.shared_with?.length}<small class="v-ell">partagé avec {enumerer(a.shared_with.map((p) => app.nomDuCompte(p.account, p.name || 'quelqu’un')))}</small>{/if}
        </a>
      </li>
    {/each}
  </ul>
{/snippet}

<section class="pel-page">
  <header class="pel-page-tete"><h1>Albums</h1><Bouton compact icone="plus" onclick={nouveau}>Nouvel album</Bouton></header>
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
