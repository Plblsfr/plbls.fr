<script lang="ts" module>
  import type { IconName } from '@plbls/ui-svelte'

  export interface Geste {
    icone: IconName
    nom: string
    label?: string
    texte?: 'plein' | 'contour'
    danger?: boolean
    off?: boolean
    run: (el: HTMLButtonElement) => void
  }
</script>

<script lang="ts">
  import { Bouton } from '@plbls/ui-svelte'

  let { gestes, label }: { gestes: Geste[]; label: string } = $props()
</script>

<nav class="pel-gestes" aria-label={label}>
  {#each gestes as g (g.icone)}
    <Bouton variante="discret" icone={g.icone} danger={g.danger} disabled={g.off} onclick={(e) => g.run(e.currentTarget as HTMLButtonElement)}>{g.nom}</Bouton>
  {/each}
</nav>
