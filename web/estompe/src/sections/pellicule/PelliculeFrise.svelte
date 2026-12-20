<script lang="ts">
  import { pluriel } from '@plbls/ui-svelte'
  import type { Mois } from './api'
  import { pellicule } from './pellicule.svelte'
  import { parAnnee } from './vues'

  let { mois }: { mois: Mois[] } = $props()

  const annees = $derived(parAnnee(mois))
  let occupe = $state('')

  async function aller(annee: string, cible: string) {
    occupe = annee
    try {
      await pellicule.atteindre(cible)
      const el = document.querySelector<HTMLElement>(`.pel-jour[data-cle^="${annee}"]`)
      el?.scrollIntoView({ block: 'start' })
    } finally { occupe = '' }
  }
</script>

{#if annees.length > 1}
  <nav class="pel-frise" aria-label="Aller à une année">
    {#each annees as a (a.annee)}
      <button type="button" class:occupe={occupe === a.annee} title={pluriel(a.total, 'élément')} onclick={() => aller(a.annee, a.mois[a.mois.length - 1].month)}>{a.annee}</button>
    {/each}
  </nav>
{/if}
