<script lang="ts">
  import { Icon, Modal, Bouton } from '@plbls/ui-svelte'
  import { router } from '../../lib/route.svelte'
  import type { Voyage, VoyagePartage } from './api'
  import Apercu from './Apercu.svelte'
  import ExportGps from './ExportGps.svelte'
  import { feuilleDeRoute, pointsApercu } from './feuille'
  import { jourDeDate } from './formats'

  let { voyage, gardeAt = '', retour = '' }: { voyage: Voyage | VoyagePartage; gardeAt?: string; retour?: string } = $props()

  const f = $derived(feuilleDeRoute(voyage))
  const jours = $derived(voyage.calcul?.jours ?? [])
  const actif = $derived(Math.max(0, Math.min((Number.parseInt(router.parametre('jour'), 10) || 1) - 1, jours.length - 1)))
  let gps = $state(false)
</script>

<article class="voy-feuille">
  <header class="voy-feuille-tete">
    {#if retour}<a class="voy-retour voy-ecran" href={retour} data-retour><Icon name="gauche" size={18} />Retour</a>{/if}
    {#if gardeAt}<span class="voy-badge voy-ecran">Hors ligne · enregistré le {new Date(gardeAt).toLocaleString('fr-FR', { day: 'numeric', month: 'long' })} à {new Date(gardeAt).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })}</span>{/if}
    <div class="voy-feuille-titres">
      <p class="voy-lab">Feuille de route · Plbls</p>
      <h2 class="voy-titre">{f.titre}</h2>
    </div>
    <p class="voy-feuille-meta">{f.periode}{#if f.vehicule}<br />{f.vehicule}{/if}</p>
    {#if retour}<Bouton variante="contour" compact class="voy-ecran" onclick={() => window.print()}><Icon name="telecharge" size={16} />Imprimer</Bouton>{/if}
  </header>
  {#if !jours.length}
    <p class="v-note">Ce voyage n’a pas encore d’itinéraire calculé.</p>
  {:else}
    <div class="voy-feuille-apercu voy-papier"><Apercu trace={voyage.calcul?.apercu} points={pointsApercu(voyage)} label="Carte de l’itinéraire complet" largeur={720} hauteur={260} /></div>
    {#if jours.length > 1}
      <div class="voy-jours voy-ecran" role="group" aria-label="Jour">
        {#each jours as j, i (j.index)}<button type="button" class="voy-chip" aria-pressed={i === actif} onclick={() => router.regler({ jour: i + 1 })}>{jourDeDate(j.date)}</button>{/each}
      </div>
    {/if}
    {#each f.jours as j, i (j.index)}
      <section class="voy-feuille-jour" class:voy-masque={i !== actif} aria-label={j.titre}>
        <h3 class="voy-titre voy-feuille-h2">{j.titre}</h3>
        <ol class="voy-feuille-lignes">
          {#each j.lignes as l, k (k)}
            <li class="voy-feuille-ligne voy-feuille-ligne--{l.genre}"><span class="voy-heure">{l.heure}</span><div><strong>{l.titre}</strong><div class="voy-lab">{l.detail}</div></div></li>
          {/each}
        </ol>
        <div class="voy-feuille-pied voy-ecran">
          <span>{j.resume}</span><strong>{j.total}{j.hotelASaisir ? ' + hôtel' : ''}</strong>
          <Bouton onclick={() => (gps = true)}>Ouvrir le {jourDeDate(jours[i].date).toLowerCase()} dans mon GPS</Bouton>
        </div>
      </section>
    {/each}
    {#if f.couts.length}
      <dl class="voy-feuille-couts">
        {#each f.couts as c (c.label)}<div><dt>{c.label}</dt><dd>{c.valeur}</dd></div>{/each}
      </dl>
    {/if}
  {/if}
  <footer class="voy-lab voy-feuille-credits">{f.credits}</footer>
</article>

{#if gps}<Modal title="Ouvrir dans mon GPS" onclose={() => (gps = false)}><ExportGps {voyage} jour={actif} /></Modal>{/if}
