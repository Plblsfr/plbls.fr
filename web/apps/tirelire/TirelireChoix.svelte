<script lang="ts">
  import { Bouton } from '@plbls/ui-svelte'
  import type { Categorie, CleCategorie } from './api'
  import { CLES, couleur, nomDe, rangDe } from './calculs'

  let { categories = null, choisi = null, sauf = null, occupe = false, libelle, onchoisir }: { categories?: Categorie[] | null; choisi?: CleCategorie | null; sauf?: CleCategorie | null; occupe?: boolean; libelle: string; onchoisir: (cle: CleCategorie) => void } = $props()

  const cles = $derived((categories?.length ? categories.map((c) => c.key) : CLES).filter((c) => c !== sauf).toSorted((a, b) => rangDe(a, categories) - rangDe(b, categories)))
</script>

<div class="tir-grille" role="group" aria-label={libelle}>
  {#each cles as cle (cle)}
    <Bouton variante="contour" class="tir-choix" aria-pressed={choisi === cle} disabled={occupe} onclick={() => onchoisir(cle)}>
      <span class="tir-puce" style:background={couleur(cle)}></span>{nomDe(cle, categories)}
    </Bouton>
  {/each}
</div>
