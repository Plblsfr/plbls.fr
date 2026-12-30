<script lang="ts">
  import { EtatVide, Icon, ctx, type IconName } from '@plbls/ui-svelte'
  import { menu } from './actions'
  import { hrefs, router } from '../../socle/lib/route.svelte'
  import { ESPACE_IA, type ResumeConversation } from './ia'
  import { ia } from './ia.svelte'
  import { atelier } from './atelier.svelte'
  import type { ResumeSession } from './atelier'

  const section = $derived(router.current.name === 'space' ? router.current.section : undefined)
  const page = $derived(section?.startsWith('i-') ? 'images' : section?.startsWith('v-') ? 'videos' : section)
  const lien = (s?: string) => hrefs.space(ESPACE_IA, s)

  type Recent = { id: string; maj: number } & ({ genre: 'discussion'; c: ResumeConversation } | { genre: 'atelier'; s: ResumeSession })
  const recents = $derived<Recent[]>([
    ...ia.index.conversations.map((c) => ({ id: c.id, maj: c.maj, genre: 'discussion' as const, c })),
    ...(ia.etat?.outils && atelier.etat?.disponible ? atelier.index.sessions.map((s) => ({ id: s.id, maj: s.maj, genre: 'atelier' as const, s })) : []),
  ].sort((a, b) => b.maj - a.maj).slice(0, 15))

  $effect(() => {
    if (ia.ouvert && ia.etat?.outils && !atelier.etat) void atelier.charger().catch(() => {})
  })

</script>

<div class="side-head"><h2>IA locale</h2></div>
{#snippet entree(icone: IconName, nom: string, s?: string, occupe = '')}
  <a class="nav-item" class:active={page === s} href={lien(s)} aria-current={page === s ? 'page' : undefined}><Icon name={icone} size={18} /><span class="grow v-ell">{nom}</span>{#if occupe}<span class="ia-actif" role="img" aria-label={occupe}></span>{/if}</a>
{/snippet}

<div class="side-list ia-nav">
  {#if ia.ouvert}
    {@render entree('maison', 'Accueil')}
    {@render entree('grid', 'Bibliothèque', 'bibliotheque')}
    {#if ia.etat?.images.disponible}
      {@render entree('image', 'Images', 'images', ia.generation ? 'Image en cours' : '')}
      {@render entree('film', 'Vidéos', 'videos', ia.video ? 'Vidéo en cours' : '')}
    {/if}
    {#if ia.etat?.outils && atelier.etat?.disponible}{@render entree('commande', 'Atelier', 'atelier')}{/if}
    {@render entree('telecharge', 'Modèles', 'modeles', ia.travaux.length ? 'Téléchargement en cours' : '')}
    <div class="side-title">Récents</div>
    <div class="ia-recentes">
      {#each recents as r (r.id)}
        {#if r.genre === 'discussion'}
          <a class="nav-item" class:active={section === `c-${r.id}`} href={lien(`c-${r.id}`)} aria-current={section === `c-${r.id}` ? 'page' : undefined} use:ctx={() => menu({ genre: 'discussion', id: r.id, titre: r.c.titre })}><Icon name="bulle" size={18} /><span class="grow v-ell">{r.c.titre}</span>{#if ia.enCours[r.id]}<span class="ia-actif" role="img" aria-label="Réponse en cours"></span>{/if}</a>
        {:else}
          <a class="nav-item" class:active={section === `a-${r.id}`} href={lien(`a-${r.id}`)} aria-current={section === `a-${r.id}` ? 'page' : undefined} title={r.s.dossier} use:ctx={() => menu({ genre: 'atelier', id: r.id, titre: r.s.titre })}><Icon name="dossier" size={18} /><span class="grow v-ell">{r.s.titre}</span>{#if atelier.vives[r.id]?.occupe}<span class="ia-actif" role="img" aria-label="Session au travail"></span>{/if}</a>
        {/if}
      {:else}
        <EtatVide discret>Rien pour l’instant.</EtatVide>
      {/each}
    </div>
    <div class="ia-outils">
      {@render entree('reglages', 'Réglages de l’IA', 'parametres')}
      <button class="nav-item" onclick={() => void ia.demanderVerrou()}><Icon name="cadenas" size={18} /><span class="grow v-ell">Verrouiller</span></button>
    </div>
  {:else}
    <EtatVide discret>{ia.etat ? 'IA verrouillée : tout reste chiffré sur cet appareil.' : 'Ouverture…'}</EtatVide>
  {/if}
</div>

<style>
  button.nav-item { text-align: left; cursor: pointer; }
  .ia-actif { flex: none; width: 7px; height: 7px; border-radius: 999px; background: var(--rose-fonce); }
  .ia-nav { overflow: hidden; }
  .ia-nav > :global(*) { flex: none; }
  .ia-nav > .ia-recentes { flex: 0 1 auto; min-height: 76px; overflow-y: auto; display: flex; flex-direction: column; gap: 1px; margin: 0 -10px; padding: 2px 10px; }
  .ia-recentes > :global(.nav-item) { flex: none; }
  .ia-outils { margin-top: auto; padding-top: var(--espace-2); display: flex; flex-direction: column; gap: 1px; }
</style>
