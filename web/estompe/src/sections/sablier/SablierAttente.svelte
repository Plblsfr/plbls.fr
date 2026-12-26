<script lang="ts">
  import { Squelette } from '@plbls/ui-svelte'
</script>

<div class="sab-g sab-g2" role="status" aria-label="Lecture des stats">
  {#each { length: 2 } as _, i (i)}
    <div class="sab-card"><Squelette largeur="40%" /><Squelette forme="bloc" hauteur="36px" largeur="60%" /><Squelette forme="bloc" hauteur="88px" /></div>
  {/each}
</div>
