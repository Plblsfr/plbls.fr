<script lang="ts">
  import { encode } from 'uqr'

  let { texte, label }: { texte: string; label: string } = $props()

  const qr = $derived(encode(texte, { border: 4 }))
  const trace = $derived(qr.data.flatMap((ligne, y) => ligne.flatMap((noir, x) => (noir ? [`M${x} ${y}h1v1h-1z`] : []))).join(''))
</script>

<svg class="p-qr" viewBox="0 0 {qr.size} {qr.size}" shape-rendering="crispEdges" role="img" aria-label={label}><path d={trace} /></svg>
