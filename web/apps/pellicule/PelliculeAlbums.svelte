<script lang="ts">
  import { Attente, Bouton, EtatVide, saisir } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { completerEntete } from '../../socle/lib/entete.svelte'
  import { router } from '../../socle/lib/route.svelte'
  import { hrefPellicule } from './vues'
  import { notify } from '../../socle/lib/ui'
  import PelliculeAlbumsCartes from './PelliculeAlbumsCartes.svelte'
  import { pellicule } from './pellicule.svelte'

  onMount(() => { void pellicule.chargerAlbums() })

  const miens = $derived((pellicule.albums ?? []).filter((a) => a.role === 'owner'))
  const recus = $derived((pellicule.albums ?? []).filter((a) => a.role !== 'owner'))

  completerEntete(() => ({ action }))

  async function nouveau() {
    const nom = (await saisir({ titre: 'Nouvel album', action: 'Créer', saisie: { label: 'Nom de l’album' } }))?.trim()
    if (!nom) return
    try { router.go(hrefPellicule('album', (await pellicule.creerAlbum(nom)).id)) } catch (e) { notify.error(e, 'Impossible de créer l’album.') }
  }
</script>

{#snippet action()}<Bouton icone="plus" onclick={nouveau}>Créer un album</Bouton>{/snippet}
<section class="pel-page">
  {#if !pellicule.albums}
    <Attente titre="Les albums ne s’affichent pas" texte="Lecture des albums…" erreur={pellicule.erreurAlbums} reessayer={() => pellicule.chargerAlbums()} />
  {:else}
    <h2 class="pel-sous-titre">Mes albums</h2>
    {#if miens.length}<PelliculeAlbumsCartes albums={miens} />{:else}<EtatVide discret>Aucun album. Choisis des photos puis « Ajouter à un album », ou crée-en un.</EtatVide>{/if}
    {#if recus.length}<h2 class="pel-sous-titre">Partagés avec moi</h2><PelliculeAlbumsCartes albums={recus} />{/if}
  {/if}
</section>
