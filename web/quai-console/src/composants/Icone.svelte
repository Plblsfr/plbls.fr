<script lang="ts">
  import { PLEINES, TRACES_CONSOLE, type NomIcone } from '../lib/icones'

  let { name, size = 18 }: { name: NomIcone; size?: number } = $props()
  const plein = $derived(PLEINES.has(name))
</script>

<svg class="icon" width={size} height={size} viewBox="0 0 24 24" fill={plein ? 'currentColor' : 'none'} stroke={plein ? 'none' : 'currentColor'} stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">
  {@html TRACES_CONSOLE[name] ?? ''}
</svg>
