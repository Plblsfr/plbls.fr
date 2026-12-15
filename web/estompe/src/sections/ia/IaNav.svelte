<script lang="ts">
  import { EtatVide, Icon } from '@plbls/ui-svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { ESPACE_IA } from './ia'
  import { ia } from './ia.svelte'

  const section = $derived(router.current.name === 'space' ? router.current.section : undefined)
  const lien = (s?: string) => hrefs.space(ESPACE_IA, s)
</script>

<div class="side-head"><h2>IA locale</h2></div>
<div class="side-list">
  {#if ia.ouvert}
    <a class="nav-item" class:active={!section} href={lien()} aria-current={!section ? 'page' : undefined}><Icon name="plus" size={18} /><span class="grow v-ell">Nouvelle discussion</span></a>
    <div class="side-title">Discussions</div>
    {#each ia.index.conversations as c (c.id)}
      <a class="nav-item" class:active={section === `c-${c.id}`} href={lien(`c-${c.id}`)} aria-current={section === `c-${c.id}` ? 'page' : undefined}><Icon name="bulle" size={18} /><span class="grow v-ell">{c.titre}</span></a>
    {:else}
      <EtatVide discret>Aucune discussion.</EtatVide>
    {/each}
    <div class="ia-outils">
      {#if ia.etat?.images.disponible}
        <a class="nav-item" class:active={section === 'images'} href={lien('images')} aria-current={section === 'images' ? 'page' : undefined}><Icon name="image" size={18} /><span class="grow v-ell">Images</span></a>
      {/if}
      <a class="nav-item" class:active={section === 'modeles'} href={lien('modeles')} aria-current={section === 'modeles' ? 'page' : undefined}><Icon name="telecharge" size={18} /><span class="grow v-ell">Modèles</span></a>
      <button class="nav-item" onclick={() => ia.verrouiller()}><Icon name="cadenas" size={18} /><span class="grow v-ell">Verrouiller</span></button>
    </div>
  {:else}
    <EtatVide discret>Espace verrouillé : tout reste chiffré sur cet appareil.</EtatVide>
  {/if}
</div>

<style>
  button.nav-item { text-align: left; cursor: pointer; }
  .ia-outils { margin-top: auto; padding-top: var(--espace-3); display: flex; flex-direction: column; gap: 1px; }
</style>
