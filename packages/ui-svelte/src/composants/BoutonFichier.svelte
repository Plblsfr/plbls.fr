<script lang="ts">
  import type { ComponentProps, Snippet } from 'svelte'
  import Bouton from './Bouton.svelte'
  import BoutonIcone from './BoutonIcone.svelte'

  type Props = Omit<ComponentProps<typeof Bouton>, 'children' | 'element' | 'onclick' | 'type'> & {
    onfichiers: (fichiers: File[]) => void
    accept?: string
    multiple?: boolean
    label?: string
    children?: Snippet
  }

  let { onfichiers, accept, multiple = false, label = 'Choisir un fichier', icone, variante = 'contour', children, ...reste }: Props = $props()
  let champ: HTMLInputElement

  function choisis() {
    const fichiers = [...(champ.files ?? [])]
    champ.value = ''
    if (fichiers.length) onfichiers(fichiers)
  }
</script>

{#if children}
  <Bouton {icone} {variante} {...reste} onclick={() => champ.click()}>{@render children()}</Bouton>
{:else}
  <BoutonIcone icone={icone ?? 'trombone'} {label} class={reste.class} disabled={reste.disabled} onclick={() => champ.click()} />
{/if}
<input bind:this={champ} type="file" {accept} {multiple} hidden onchange={choisis} />
