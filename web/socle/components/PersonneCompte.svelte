<script lang="ts">
  import { initials } from '../lib/format'
  import { messagerie, nomDuCompte } from '../messagerie'

  let { sub = '', nom, detail = false }: { sub?: string | null; nom: string; detail?: boolean } = $props()
  const m = messagerie()
  const affiche = $derived(nomDuCompte(sub, nom))
</script>

<span class="pc-compte">{#if m}<m.Avatar pseudo={affiche} userId={m.idDuCompte(sub)} size="sm" />{:else}<span class="plbls-avatar av av-c1 plbls-avatar--sm" data-initiales={initials(affiche)} aria-hidden="true"></span>{/if}<span class="v-ell">{affiche}</span>{#if detail && nom !== affiche}<span class="pc-origine v-ell">{nom}</span>{/if}</span>

<style>
  .pc-compte { display: inline-flex; align-items: center; gap: 8px; min-width: 0; max-width: 100%; vertical-align: middle; }
  .pc-origine { color: var(--gris); font-size: 13px; font-weight: 400; }
</style>
