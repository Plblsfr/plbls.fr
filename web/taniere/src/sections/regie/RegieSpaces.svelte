<script lang="ts">
  import { bytes, partsDisque, type Space } from './regie'

  let { disques }: { disques: Space[] } = $props()
</script>

{#each disques as d (d.path)}
  {@const pris = d.total - d.free}
  <div class="ad-carte pad rg-disque">
    <b class="rg-chemin">{disques.length > 1 ? d.path : 'Disque médias'}</b>
    <p><strong>{bytes(pris)}</strong> pris sur {bytes(d.total)}</p>
    <div class="rg-parts" role="img" aria-label="{bytes(pris)} pris sur {bytes(d.total)}, {bytes(d.free)} libres">
      {#each partsDisque(d) as p (p.nom)}<i style:width="{(p.taille / d.total) * 100}%" style:background={p.couleur}></i>{/each}
    </div>
    <p class="ad-doux">{bytes(d.free) || '0 o'} libres</p>
    <ul>{#each partsDisque(d) as p (p.nom)}<li><i style:background={p.couleur}></i><span class="ad-grow">{p.nom}</span><span>{bytes(p.taille)}</span></li>{/each}</ul>
  </div>
{/each}

<style>
  .rg-disque { display: flex; flex-direction: column; gap: 10px; }
  .rg-disque p { margin: 0; }
  .rg-chemin { overflow-wrap: anywhere; }
  .rg-disque strong { font-family: var(--f-titre); font-size: 30px; letter-spacing: -.03em; line-height: 1.1; }
  .rg-parts { display: flex; gap: 2px; height: 12px; overflow: hidden; border-radius: var(--r-p); background: var(--papier-3); }
  .rg-parts i { flex: none; height: 100%; }
  .rg-disque ul { display: flex; flex-direction: column; gap: 6px; margin: 0; padding: 4px 0 0; list-style: none; font-size: 14px; font-variant-numeric: tabular-nums; }
  .rg-disque li { display: flex; align-items: center; gap: 9px; }
  .rg-disque li i { width: 10px; height: 10px; border-radius: 3px; }
</style>
