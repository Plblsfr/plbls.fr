<script lang="ts">
  import { Icon, Progression } from '@plbls/ui-svelte'
  import { hrefs, router } from '../../../../web/estompe/src/lib/route.svelte'
  import { editeur } from './montage.svelte'
  import { ESPACE, jeuxDe, PAGE_MONTAGES, PAGE_REGLAGES, partUtilisee, PLACE_BIENTOT, taille } from './replay'
  import { ouvrirDossier, replay } from './replay.svelte'

  const section = $derived(router.page.name === 'space' ? router.page.section : undefined)
  const jeux = $derived(jeuxDe(replay.clips))
</script>

<div class="side-head"><h2>Clips</h2></div>
<div class="side-list">
  <a class="nav-item" class:active={!section} href={hrefs.space(ESPACE)} aria-current={!section ? 'page' : undefined}>
    <Icon name="clips" size={18} /><span class="grow v-ell">Tous les clips</span>{#if replay.clips.length}<span class="v-mono v-mute">{replay.clips.length}</span>{/if}
  </a>
  {#if editeur.projets.length || section === PAGE_MONTAGES}
    <a class="nav-item" class:active={section === PAGE_MONTAGES} href={hrefs.space(ESPACE, PAGE_MONTAGES)} aria-current={section === PAGE_MONTAGES ? 'page' : undefined}>
      <Icon name="ciseaux" size={18} /><span class="grow v-ell">Montages en cours</span>{#if editeur.projets.length}<span class="v-mono v-mute">{editeur.projets.length}</span>{/if}
    </a>
  {/if}
  {#if jeux.length > 1}
    <div class="side-title">Jeux</div>
    {#each jeux as j (j.jeu)}
      <a class="nav-item" class:active={section === j.jeu} href={hrefs.space(ESPACE, encodeURIComponent(j.jeu))} aria-current={section === j.jeu ? 'page' : undefined}>
        <Icon name="cible" size={18} /><span class="grow v-ell">{j.jeu}</span><span class="v-mono v-mute">{j.nombre}</span>
      </a>
    {/each}
  {/if}
  {#if replay.stockage}
    {@const s = replay.stockage}
    <div class="rn-place">
      <span>Espace utilisé</span><span>{taille(s.utiliseOctets)} sur {taille(s.quotaOctets)}</span>
      <Progression class="rn-barre" label="Espace utilisé" valeur={partUtilisee(s)} texte="{taille(s.utiliseOctets)} sur {taille(s.quotaOctets)}" seuilDanger={PLACE_BIENTOT / 100} />
    </div>
  {/if}
  <button class="nav-item" onclick={ouvrirDossier}><Icon name="external" size={18} /><span class="grow v-ell">Ouvrir le dossier</span></button>
  <a class="nav-item" class:active={section === PAGE_REGLAGES} href={hrefs.space(ESPACE, PAGE_REGLAGES)} aria-current={section === PAGE_REGLAGES ? 'page' : undefined}><Icon name="reglages" size={18} /><span class="grow v-ell">Réglages</span></a>
</div>

<style>
  .rn-place { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 6px 12px; margin: var(--espace-4) var(--espace-2) var(--espace-2); font-size: 13px; color: var(--gris); }
  .rn-place :global(.rn-barre) { flex: 1 0 100%; }
  button.nav-item { text-align: left; cursor: pointer; }
</style>
