<script lang="ts">
  import { BoutonIcone } from '@plbls/ui-svelte'
  import type { Valeur } from './postgres'

  let { label, colonnes, lignes, tri = '', desc = false, trier, ouvrir }: { label: string; colonnes: string[]; lignes: Valeur[][]; tri?: string; desc?: boolean; trier?: (colonne: string) => void; ouvrir?: (ligne: Valeur[]) => void } = $props()
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="pg-grille" role="region" aria-label={label} tabindex="0">
  <table class="plbls-table">
    <thead><tr>
      {#if ouvrir}<th class="pg-outil"><span class="v-sr">Modifier</span></th>{/if}
      {#each colonnes as c, i (i)}
        <th scope="col" aria-sort={tri === c ? (desc ? 'descending' : 'ascending') : undefined}>
          {#if trier}<button class="plbls-table__tri" onclick={() => trier(c)}>{c}{#if tri === c}<span class="plbls-table__fleche" aria-hidden="true">{desc ? '↓' : '↑'}</span>{/if}</button>{:else}{c}{/if}
        </th>
      {/each}
    </tr></thead>
    <tbody>
      {#each lignes as l, n (n)}
        <tr>
          {#if ouvrir}<td class="pg-outil"><BoutonIcone icone="crayon" taille="sm" label="Modifier la ligne {n + 1}" titre="Modifier" onclick={() => ouvrir(l)} /></td>{/if}
          {#each l as v, i (i)}<td title={v ?? undefined}>{#if v === null}<span class="pg-nul">NULL</span>{:else}{v}{/if}</td>{/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>
