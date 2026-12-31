<script lang="ts">
  import { Attente } from '@plbls/ui-svelte'
  import type { Component } from 'svelte'
  import type { Lieu } from './lib/route.svelte'

  let { page, onglet, ici }: { page: string; onglet: string; ici: Lieu } = $props()

  const ECRANS: Record<string, () => Promise<{ default: Component<any> }>> = {
    accueil: () => import('./pages/Accueil.svelte'),
    personnes: () => import('./pages/Personnes.svelte'),
    droits: () => import('./pages/Droits.svelte'),
    retours: () => import('./pages/Retours.svelte'),
    medias: () => import('./pages/Medias.svelte'),
    entracte: () => import('./pages/Entracte.svelte'),
    machines: () => import('./pages/Machines.svelte'),
    deploiement: () => import('./pages/Deploiement.svelte'),
    services: () => import('./pages/Services.svelte'),
    variables: () => import('./pages/Variables.svelte'),
    terminal: () => import('./pages/Terminal.svelte'),
    bases: () => import('./pages/Bases.svelte'),
    securite: () => import('./pages/Securite.svelte'),
    journal: () => import('./pages/Journal.svelte'),
    reglages: () => import('./pages/Reglages.svelte'),
  }
  // svelte-ignore state_referenced_locally
  let ecran = $state.raw(ECRANS[page]())
  // svelte-ignore state_referenced_locally
  const reessayer = () => { ecran = ECRANS[page](); return ecran }
</script>

{#await ecran}<div class="ad-page"><Attente texte="Ouverture…" {reessayer} /></div>
{:then { default: Ecran }}<Ecran {onglet} {ici} />
{:catch}<div class="ad-page"><Attente titre="Cette page n’a pas pu s’ouvrir" erreur="Vérifie ta connexion, puis recharge la page." reessayer={() => location.reload()} /></div>{/await}
