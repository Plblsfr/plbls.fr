<script lang="ts">
  import { BoutonIcone, Icon } from '@plbls/ui-svelte'
  import { router } from '../../socle/lib/route.svelte'
  import type { Categorie, Historique } from './api'
  import { hauteur, milieu, mouvements, moyenneHistorique, titreDe } from './calculs'
  import { ecartRond, eurosRonds, moisSeul, sensDe } from './formats'
  import { hrefMois } from './vues'

  let { historique, categories = null }: { historique: Historique; categories?: Categorie[] | null } = $props()

  const points = $derived(historique.periods)
  const choisi = $derived(points.findIndex((p) => p.id === router.parametre('periode')))
  const ici = $derived(choisi < 0 ? points.length - 1 : choisi)
  const point = $derived(points[ici] ?? null)
  const max = $derived(Math.max(0, ...points.map((p) => p.total)))
  const moyenne = $derived(moyenneHistorique(points))
  const bouge = $derived(mouvements(points, categories))
  const nom = (i: number) => `${titreDe(points[i])}${points[i].current ? ' (en cours)' : ''}`
  const choisir = (i: number) => router.regler({ periode: points[i].id })
</script>

<header class="tir-intro">
  <p class="tir-note" style:font-size="14px">Tes dépenses sur {points.length} mois. Touche une barre pour la voir.</p>
</header>

<div class="tir-corps tir-etroit">
  {#if !points.length}
    <p class="tir-note" style:padding="24px 8px">Pas encore assez de relevés pour montrer une évolution.</p>
  {:else}
    <section class="tir-graphe" aria-label="Dépenses par période">
      <div class="tir-graphe-tete">
        <BoutonIcone icone="gauche" label="Mois précédent" disabled={ici <= 0} onclick={() => choisir(ici - 1)} />
        <p aria-live="polite"><span class="tir-texte">{point ? nom(ici) : ''}</span><strong>{point ? eurosRonds(point.total) : ''}</strong></p>
        <BoutonIcone icone="droite" label="Mois suivant" disabled={ici >= points.length - 1} onclick={() => choisir(ici + 1)} />
      </div>
      {#if moyenne !== null && max > 0}<p class="tir-note tir-moyenne-texte"><span aria-hidden="true"></span>Moyenne sur {moyenne.mois} mois : {eurosRonds(moyenne.montant)}</p>{/if}
      <div class="tir-barres">
        {#if moyenne !== null && max > 0}
          <div class="tir-moyenne" style:bottom="{hauteur(moyenne.montant, max)}%"></div>
        {/if}
        {#each points as p, i (p.id)}
          <button class="tir-barre" class:tir-barre--encours={p.current} aria-pressed={i === ici} aria-label="{nom(i)} : {eurosRonds(p.total)}" onclick={() => choisir(i)}>
            <span style:height="{hauteur(p.total, max)}%"></span>
          </button>
        {/each}
      </div>
      <div class="tir-initiales" aria-hidden="true">{#each points as p (p.id)}<span>{moisSeul(milieu(p)).charAt(0).toUpperCase()}</span>{/each}</div>
      {#if point}
        <div style:display="flex" style:justify-content="center" style:padding-top="8px">
          <a class="tir-lien" href={hrefMois(ici === points.length - 1 ? undefined : point.id)}>Voir {titreDe(point).toLowerCase()}<Icon name="droite" size={16} /></a>
        </div>
      {/if}
    </section>

    {#if bouge.length}
      <section aria-labelledby="tir-bouge">
        <ul class="tir-mouvements">
          <li><h2 class="tir-etiquette" id="tir-bouge">Ce qui a le plus bougé sur l’année</h2></li>
          {#each bouge as m (m.key)}
            <li><span>{m.nom}</span><span class="tir-fort tir-{sensDe(m.ecart)}">{ecartRond(m.ecart)} / mois</span></li>
          {/each}
        </ul>
      </section>
    {/if}
  {/if}
</div>
