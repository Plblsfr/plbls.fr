<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import type { Categorie, CleCategorie, Periode, Reglage, Resume } from './api'
  import { abregeDe, couleur, descriptionAnneau, ecartTotal, lignes, moisDe, segmentsDe, titreDe, trier, voisines } from './calculs'
  import { ecartRond, eurosRonds, leJour, pluriel, sensDe } from './formats'
  import TirelireAnneau from './TirelireAnneau.svelte'
  import { hrefCategorie, hrefMois } from './vues'

  let { resume, precedent = null, periodes = null, categories = null, reglage = null, onmenu }: {
    resume: Resume & { period: Periode }; precedent?: Resume | null; periodes?: Periode[] | null; categories?: Categorie[] | null; reglage?: Reglage | null; onmenu?: () => void
  } = $props()

  let choisi = $state<CleCategorie | null>(null)

  const liste = $derived(lignes(resume, precedent, categories))
  const ligne = $derived(liste.find((l) => l.key === choisi) ?? null)
  const avant = $derived(resume.previous?.period ?? null)
  const nav = $derived(voisines(periodes ?? [resume.period], resume.period.id))
  const plusRecente = $derived(trier(periodes ?? []).at(-1)?.id)
  const lienVers = (p: Periode) => (p.id === plusRecente ? hrefMois() : hrefMois(p.id))
  const total = $derived(ecartTotal(resume))
  const versus = (e: number | null) => (e === null || !avant ? '' : `${ecartRond(e)} vs ${moisDe(avant)}`)
  const etat = $derived(resume.period.current && resume.known_through ? `en cours · relevés jusqu’au ${leJour(resume.known_through)}` : resume.period.complete ? '' : 'période incomplète')
  const modeTexte = $derived(!reglage ? '' : reglage.period === 'jour' ? `du ${reglage.start_day === 1 ? '1er' : reglage.start_day} de chaque mois` : reglage.period === 'paie' ? 'à partir du jour de la paie' : 'mois calendaires')
  const aConfirmer = $derived(resume.to_confirm.amount > 0 || resume.questions > 0)
</script>

<header class="tir-mois">
  {#if onmenu}<button class="ib burger" onclick={onmenu} aria-label="Menu"><Icon name="menu" /></button>{/if}
  <div class="tir-mois-nav">
  {#if nav.precedente}
    <a class="tir-ib" href={lienVers(nav.precedente)} aria-label="Période précédente : {titreDe(nav.precedente)}"><Icon name="gauche" size={20} /></a>
  {:else}
    <span class="tir-ib" role="link" aria-disabled="true" aria-label="Pas de période précédente"><Icon name="gauche" size={20} /></span>
  {/if}
  <div class="tir-mois-titre">
    <h1>{titreDe(resume.period)}</h1>
    {#if etat}<span>{etat}</span>{/if}
  </div>
  {#if nav.suivante}
    <a class="tir-ib" href={lienVers(nav.suivante)} aria-label="Période suivante : {titreDe(nav.suivante)}"><Icon name="droite" size={20} /></a>
  {:else}
    <span class="tir-ib" role="link" aria-disabled="true" aria-label="Pas de période suivante"><Icon name="droite" size={20} /></span>
  {/if}
  </div>
</header>

<div class="tir-corps">
  <div class="tir-accueil">
    <section class="tir-anneau-zone" aria-label="Répartition">
      <TirelireAnneau segments={segmentsDe(liste, resume)} {choisi} description={descriptionAnneau(liste, resume)} onretour={() => (choisi = null)}
        titre={ligne ? ligne.nom : 'dépensé'} montant={eurosRonds(ligne ? ligne.montant : resume.total)}
        sous={versus(ligne ? ligne.ecart : total)} sens={sensDe((ligne ? ligne.ecart : total) ?? 0)} />
      <div class="tir-sous-anneau">
        {#if ligne}
          <a class="tir-lien" href={hrefCategorie(ligne.key, resume.period.id)}>Voir les opérations<Icon name="droite" size={16} /></a>
        {:else if resume.average}
          <span class="tir-note">moyenne habituelle {eurosRonds(resume.average.total)}</span>
        {/if}
      </div>
    </section>

    {#if aConfirmer}
      <a class="tir-confirmer" href={hrefs.tirelire('questions')}>
        <span class="tir-hachure" aria-hidden="true"></span>
        <span class="tir-confirmer-texte">
          {#if resume.to_confirm.amount > 0}
            <span class="tir-fort">{eurosRonds(resume.to_confirm.amount)} à confirmer</span>
            <span class="tir-note">{pluriel(resume.to_confirm.operations, 'opération', 'opérations')}, la partie hachurée</span>
          {:else}
            <span class="tir-fort">{pluriel(resume.questions, 'opération à confirmer', 'opérations à confirmer')}</span>
            <span class="tir-note">sur d’autres périodes</span>
          {/if}
        </span>
        <span class="tir-confirmer-action">Classer</span>
      </a>
    {/if}

    <section class="tir-tableau" aria-label="Dépenses par catégorie">
      {#if liste.length}
        <div class="tir-tableau-tete" aria-hidden="true"><span>Catégorie</span><span class="tir-col-montant">{abregeDe(resume.period)}</span>{#if avant}<span class="tir-col-ecart">vs {abregeDe(avant).toLowerCase()}</span>{/if}</div>
        {#each liste as l (l.key)}
          {@const ici = choisi === l.key}
          <button class="tir-rangee" aria-pressed={ici} onclick={() => (choisi = ici ? null : l.key)}
            aria-label="{l.nom} : {eurosRonds(l.montant)}{l.ecart !== null && avant ? `, ${ecartRond(l.ecart)} par rapport à ${moisDe(avant)}` : ''}">
            <span class="tir-puce" style:background={couleur(l.key)}></span>
            <span class="tir-rangee-nom">{l.nom}</span>
            <span class="tir-col-montant">{eurosRonds(l.montant)}</span>
            {#if avant}<span class="tir-col-ecart tir-{l.ecart === null ? 'egal' : sensDe(l.ecart)}">{l.ecart === null ? '—' : ecartRond(l.ecart)}</span>{/if}
          </button>
        {/each}
      {:else}
        <p class="tir-note" style:padding="12px">Aucune dépense sur cette période.</p>
      {/if}
      {#if resume.income || resume.savings}
        <p class="tir-hors tir-note">
          {#if resume.income}<span>Revenus <span class="tir-fort tir-credit">{eurosRonds(resume.income)}</span></span>{/if}
          {#if resume.savings}<span>Épargne <span class="tir-fort">{eurosRonds(resume.savings)}</span></span>{/if}
        </p>
      {/if}
      <p class="tir-pied">{#if modeTexte}Périodes : {modeTexte} ·{' '}{/if}<a href={hrefs.tirelire('reglages')}>{modeTexte ? 'Changer' : 'Réglage des périodes'}</a></p>
    </section>
  </div>
</div>
