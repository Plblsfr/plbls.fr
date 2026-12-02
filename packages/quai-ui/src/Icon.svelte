<script lang="ts">
  import { hote, type NomIconeQuai } from './hote'

  let { name, size }: { name: NomIconeQuai; size?: number } = $props()
  const Icone = hote().composants.Icone
</script>

<Icone {name} {size} />
