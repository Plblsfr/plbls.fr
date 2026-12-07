<script lang="ts">
  type Props = {
    valeur?: number
    max?: number
    label?: string
    texte?: string
    ton?: 'encre' | 'rose' | 'danger'
    seuilDanger?: number
    indetermine?: boolean
    class?: string
  }

  let { valeur = 0, max = 100, label, texte, ton = 'encre', seuilDanger, indetermine = false, class: classe = '' }: Props = $props()
  const part = $derived(indetermine ? 1 : max > 0 ? Math.min(1, Math.max(0, valeur / max)) : 0)
  const teinte = $derived(seuilDanger !== undefined && part >= seuilDanger ? 'danger' : ton)
</script>

{#if label}
  <div class="v-prog {classe}" class:rose={teinte === 'rose'} class:prog-danger={teinte === 'danger'} class:prog-indetermine={indetermine} role="progressbar" aria-label={label} aria-valuemin={indetermine ? undefined : 0} aria-valuemax={indetermine ? undefined : max} aria-valuenow={indetermine ? undefined : Math.round(valeur)} aria-valuetext={texte}>
    <i style:width="{part * 100}%"></i>
  </div>
{:else}
  <span class="v-prog {classe}" class:rose={teinte === 'rose'} class:prog-danger={teinte === 'danger'} class:prog-indetermine={indetermine} aria-hidden="true"><i style:width="{part * 100}%"></i></span>
{/if}

<style>
  span.v-prog { display: block; }
  .prog-danger > i { background: var(--danger); }
  .prog-indetermine > i { opacity: 0.35; }
</style>
