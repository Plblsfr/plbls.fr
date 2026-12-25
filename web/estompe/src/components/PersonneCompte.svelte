<script lang="ts">
  import { app } from '../lib/store.svelte'
  import Avatar from './Avatar.svelte'

  let { sub = '', nom, detail = false }: { sub?: string | null; nom: string; detail?: boolean } = $props()
  const connu = $derived(app.duCompte(sub))
  const affiche = $derived(app.nomDuCompte(sub, nom))
</script>

<span class="pc-compte"><Avatar pseudo={affiche} userId={connu?.id} size="sm" /><span class="v-ell">{affiche}</span>{#if detail && nom !== affiche}<span class="pc-origine v-ell">{nom}</span>{/if}</span>

<style>
  .pc-compte { display: inline-flex; align-items: center; gap: 8px; min-width: 0; max-width: 100%; vertical-align: middle; }
  .pc-origine { color: var(--gris); font-size: 13px; font-weight: 400; }
</style>
