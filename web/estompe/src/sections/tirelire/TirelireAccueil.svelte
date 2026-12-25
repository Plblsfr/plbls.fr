<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import { completerEntete } from '../../lib/entete.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import type { Categorie, CleCategorie, Periode, Reglage, Resume } from './api'
  import { abregeDe, comparaison, couleur, descriptionAnneau, ecartTotal, lignes, repere, segmentsDe, texteMoyenne, titreDe, trier, voisines } from './calculs'
  import { ecartRond, eurosRonds, leJour, pluriel, sensDe } from './formats'
  import TirelireAnneau from './TirelireAnneau.svelte'
  import { hrefCategorie, hrefMois } from './vues'

  let { resume, precedent = null, periodes = null, categories = null, reglage = null }: {
    resume: Resume & { period: Periode }; precedent?: Resume | null; periodes?: Periode[] | null; categories?: Categorie[] | null; reglage?: Reglage | null
  } = $props()

  let choisi = $state<CleCategorie | null>(null)

  const liste = $derived(lignes(resume, precedent, categories))
  const ligne = $derived(liste.find((l) => l.key === choisi) ?? null)
  const avant = $derived(repere(resume))
  const nav = $derived(voisines(periodes ?? [resume.period], resume.period.id))
  const plusRecente = $derived(trier(periodes ?? []).at(-1)?.id)
  const lienVers = (p: Periode) => (p.id === plusRecente ? hrefMois() : hrefMois(p.id))
  const total = $derived(ecartTotal(resume))
  const ecart = $derived(ligne ? ligne.ecart : total)
  const etat = $derived(resume.period.current && resume.known_through ? `en cours · relevés jusqu’au ${leJour(resume.known_through)}` : resume.period.complete ? '' : 'période incomplète')
  const modeTexte = $derived(!reglage ? '' : reglage.period === 'jour' ? `du ${reglage.start_day === 1 ? '1er' : reglage.start_day} de chaque mois` : reglage.period === 'paie' ? 'à partir du jour de la paie' : 'du 1er au dernier jour du mois')
  const aConfirmer = $derived(resume.to_confirm.amount > 0 || resume.questions > 0)

  completerEntete(() => ({ titre: titreDe(resume.period), detail: etat || undefined }))
</script>

<div class="tir-corps">
  <div class="tir-accueil">
    <section class="tir-anneau-zone" aria-label="Répartition">
      <div class="tir-periode">
        {#if nav.precedente}
          <a class="v-ib tir-voisine" href={lienVers(nav.precedente)} aria-label="Période précédente : {titreDe(nav.precedente)}"><Icon name="gauche" size={20} /></a>
        {:else}
          <span class="v-ib tir-voisine" role="link" aria-disabled="true" aria-label="Pas de période précédente"><Icon name="gauche" size={20} /></span>
        {/if}
        <TirelireAnneau segments={segmentsDe(liste, resume)} {choisi} description={descriptionAnneau(liste, resume)}
          titre={ligne ? ligne.nom : 'dépensé'} montant={eurosRonds(ligne ? ligne.montant : resume.total)} />
        {#if nav.suivante}
          <a class="v-ib tir-voisine" href={lienVers(nav.suivante)} aria-label="Période suivante : {titreDe(nav.suivante)}"><Icon name="droite" size={20} /></a>
        {:else}
          <span class="v-ib tir-voisine" role="link" aria-disabled="true" aria-label="Pas de période suivante"><Icon name="droite" size={20} /></span>
        {/if}
      </div>
      <div class="tir-sous-anneau">
        {#if avant && ecart !== null}<p class="tir-compare tir-{sensDe(ecart)}">{comparaison(ecart, avant.phrase)}</p>{/if}
        {#if resume.average}<p class="tir-note">{texteMoyenne(resume.average.periods.length)} : {eurosRonds(resume.average.total)}</p>{/if}
      </div>
    </section>

    {#if aConfirmer}
      <a class="tir-confirmer" href={hrefs.tirelire('questions')}>
        <span class="tir-hachure" aria-hidden="true"></span>
        <span class="tir-confirmer-texte">
          {#if resume.to_confirm.amount > 0}
            <span class="tir-fort">{eurosRonds(resume.to_confirm.amount)} à classer</span>
            <span class="tir-note">{pluriel(resume.to_confirm.operations, 'dépense', 'dépenses')}, la partie hachurée</span>
          {:else}
            <span class="tir-fort">{pluriel(resume.questions, 'dépense à classer', 'dépenses à classer')}</span>
            <span class="tir-note">sur d’autres périodes</span>
          {/if}
        </span>
        <span class="tir-confirmer-action">Classer</span>
      </a>
    {/if}

    <section class="tir-tableau" aria-label="Dépenses par catégorie">
      {#if liste.length}
        <div class="tir-tableau-tete" aria-hidden="true"><span>Catégorie</span><span class="tir-col-montant">{abregeDe(resume.period)}</span>{#if avant}<span class="tir-col-ecart">{avant.colonne}</span>{/if}<span class="tir-col-suite"></span></div>
        {#each liste as l (l.key)}
          <a class="tir-rangee" class:tir-rangee--choisie={choisi === l.key} href={hrefCategorie(l.key, resume.period.id)}
            onpointerenter={(e) => { if (e.pointerType === 'mouse') choisi = l.key }} onpointerleave={() => (choisi = null)}
            onfocus={(e) => { if (e.currentTarget.matches(':focus-visible')) choisi = l.key }} onblur={() => (choisi = null)}
            aria-label="{l.nom} : {eurosRonds(l.montant)}{l.ecart !== null && avant ? `, ${comparaison(l.ecart, avant.phrase).toLowerCase()}` : ''}">
            <span class="tir-puce" style:background={couleur(l.key)}></span>
            <span class="tir-rangee-nom">{l.nom}</span>
            <span class="tir-col-montant">{eurosRonds(l.montant)}</span>
            {#if avant}<span class="tir-col-ecart tir-{l.ecart === null ? 'egal' : sensDe(l.ecart)}">{l.ecart === null ? '—' : ecartRond(l.ecart)}</span>{/if}
            <span class="tir-col-suite"><Icon name="droite" size={16} /></span>
          </a>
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
