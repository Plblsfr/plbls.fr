<script lang="ts">
  type Props = {
    valeur: number
    max?: number
    label: string
    texte?: string
    ton?: 'encre' | 'rose' | 'danger'
    seuilDanger?: number
    class?: string
  }

  let { valeur, max = 100, label, texte, ton = 'encre', seuilDanger, class: classe = '' }: Props = $props()
  const part = $derived(max > 0 ? Math.min(1, Math.max(0, valeur / max)) : 0)
  const teinte = $derived(seuilDanger !== undefined && part >= seuilDanger ? 'danger' : ton)
</script>

<div class="v-prog {classe}" class:rose={teinte === 'rose'} class:prog-danger={teinte === 'danger'} role="progressbar" aria-label={label} aria-valuemin={0} aria-valuemax={max} aria-valuenow={Math.round(valeur)} aria-valuetext={texte}>
  <i style:width="{part * 100}%"></i>
</div>

<style>
  .prog-danger > i { background: var(--danger); }
</style>
