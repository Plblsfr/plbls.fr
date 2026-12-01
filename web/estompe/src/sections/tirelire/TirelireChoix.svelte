<script lang="ts">
  import type { Categorie, CleCategorie } from './api'
  import { CLES, couleur, nomDe, rangDe } from './calculs'

  let { categories = null, choisi = null, occupe = false, libelle, onchoisir }: { categories?: Categorie[] | null; choisi?: CleCategorie | null; occupe?: boolean; libelle: string; onchoisir: (cle: CleCategorie) => void } = $props()

  const cles = $derived((categories?.length ? categories.map((c) => c.key) : CLES).toSorted((a, b) => rangDe(a, categories) - rangDe(b, categories)))
</script>

<div class="tir-grille" role="group" aria-label={libelle}>
  {#each cles as cle (cle)}
    <button class="tir-choix" aria-pressed={choisi === cle} disabled={occupe} onclick={() => onchoisir(cle)}>
      <span class="tir-puce" style:background={couleur(cle)}></span>{nomDe(cle, categories)}
    </button>
  {/each}
</div>
