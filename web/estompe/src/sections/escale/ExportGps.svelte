<script lang="ts">
  import type { Voyage, VoyagePartage } from './api'
  import { jourDeDate, km } from './formats'
  import { gpx, lienApple, liensGoogle, lienWaze, nomFichier, pointsDuJour } from './gps'

  let { voyage, jour = 0 }: { voyage: Voyage | VoyagePartage; jour?: number } = $props()

  let actif = $state(0)
  $effect(() => { actif = jour })

  const jours = $derived(voyage.calcul?.jours ?? [])
  const j = $derived(jours[actif])
  const points = $derived(j ? pointsDuJour(j) : [])
  const google = $derived(liensGoogle(points))
  const options = $derived(j ? [j.options.eviter_peages ? 'sans péage' : 'avec péages', j.options.eviter_autoroutes ? 'sans autoroute' : '', j.options.eviter_ferries ? 'sans ferry' : ''].filter(Boolean).join(', ') : '')

  function telecharger() {
    if (!j) return
    const url = URL.createObjectURL(new Blob([gpx(`${voyage.titre} · ${jourDeDate(j.date)}`, points)], { type: 'application/gpx+xml' }))
    const a = document.createElement('a')
    a.href = url
    a.download = nomFichier(voyage.titre, j.index)
    a.click()
    URL.revokeObjectURL(url)
  }
</script>

{#if !jours.length}
  <p class="v-note">Calculez l’itinéraire pour l’exporter.</p>
{:else}
  <div class="voy-gps">
    {#if jours.length > 1}
      <div class="voy-jours" role="group" aria-label="Jour">
        {#each jours as x, i (x.index)}<button type="button" class="voy-chip" aria-pressed={i === actif} onclick={() => (actif = i)}>{jourDeDate(x.date)}</button>{/each}
      </div>
    {/if}
    <div class="voy-gps-trajet">
      {points.map((p) => p.nom).join(' → ')}
      <div class="voy-lab">{km(j.distance_m)} · options : {options}</div>
    </div>
    <ul class="voy-gps-liens">
      {#each google as lien, i (lien)}
        <li><a class="voy-gps-lien" href={lien} target="_blank" rel="noopener noreferrer"><span><b>Google Maps{google.length > 1 ? ` (${i + 1}/${google.length})` : ''}</b><span class="voy-lab">{google.length > 1 ? 'Le jour est découpé : 9 étapes au plus par lien' : 'Toutes les étapes du jour (9 au plus)'}</span></span></a></li>
      {/each}
      <li><a class="voy-gps-lien" href={lienApple(points)} target="_blank" rel="noopener noreferrer"><span><b>Apple Plans</b><span class="voy-lab">Toutes les étapes du jour</span></span></a></li>
      <li><a class="voy-gps-lien" href={lienWaze(points)} target="_blank" rel="noopener noreferrer"><span><b>Waze</b><span class="voy-lab">Destination du jour seulement : Waze ne prend pas d’étapes</span></span></a></li>
      <li><button type="button" class="voy-gps-lien" onclick={telecharger}><span><b>Fichier GPX</b><span class="voy-lab">Pour un GPS ou une autre appli</span></span></button></li>
    </ul>
    <p class="voy-lab">L’appli peut proposer un autre trajet que celui calculé ici : les heures et les coûts restent ceux d’Estompe.</p>
  </div>
{/if}
