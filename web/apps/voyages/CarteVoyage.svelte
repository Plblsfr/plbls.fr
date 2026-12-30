<script lang="ts">
  import type { Voyage, VoyagePartage } from './api'
  import Apercu from './Apercu.svelte'
  import { pointsApercu, resumeCarte } from './feuille'

  let { voyage, href }: { voyage: Voyage | VoyagePartage; href?: string } = $props()

  const r = $derived(resumeCarte(voyage))
</script>

{#if r}
  <article class="voy-card" aria-label="Voyage {r.titre}">
    <div class="voy-card-apercu"><Apercu trace={voyage.calcul?.apercu} points={pointsApercu(voyage)} label="Aperçu de l’itinéraire {r.titre}" hauteur={240} /></div>
    <div class="voy-card-corps">
      <div><p class="voy-lab">Voyage · {r.periode}</p><p class="voy-card-titre">{r.titre}</p></div>
      <dl class="voy-card-chiffres">
        <div><dt class="voy-lab">Distance</dt><dd>{r.distance}</dd></div>
        <div><dt class="voy-lab">Route</dt><dd>{r.route}</dd></div>
        <div class="voy-card-cout"><dt class="voy-lab">Coût</dt><dd>{r.cout}</dd></div>
      </dl>
      <ol class="voy-card-etapes">
        {#each r.lignes as l, i (i)}<li><span class="voy-heure">{l.quand}</span>{l.texte}</li>{/each}
      </ol>
      <p class="voy-lab">{r.couts}</p>
      {#if href}<a class="plbls-button voy-card-ouvrir" {href}>Ouvrir le voyage</a>{/if}
    </div>
  </article>
{/if}
