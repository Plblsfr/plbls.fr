<script lang="ts">
  import { Segments } from '@plbls/ui-svelte'

  let { options, valeur, onchange }: { options: { valeur: string; label: string; compte?: number }[]; valeur: string | undefined; onchange: (v: string) => void } = $props()
</script>

<Segments class="acc-services" label="Service" {valeur} {onchange} {options} />
<select class="plbls-select acc-service-liste" aria-label="Service" value={valeur} onchange={(e) => onchange(e.currentTarget.value)}>
  {#each options as o (o.valeur)}<option value={o.valeur}>{o.label}{o.compte ? ` (${o.compte})` : ''}</option>{/each}
</select>
