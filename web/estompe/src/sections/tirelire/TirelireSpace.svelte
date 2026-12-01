<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import Icon from '../../components/Icon.svelte'
  import Loader from '../../components/Loader.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { moyenneAvant } from './calculs'
  import TirelireAbonnements from './TirelireAbonnements.svelte'
  import TirelireAccueil from './TirelireAccueil.svelte'
  import TirelireBarre from './TirelireBarre.svelte'
  import TirelireCategorie from './TirelireCategorie.svelte'
  import TirelireEvolution from './TirelireEvolution.svelte'
  import TirelireImport from './TirelireImport.svelte'
  import TirelireQuestions from './TirelireQuestions.svelte'
  import TirelireReglages from './TirelireReglages.svelte'
  import { tirelire } from './tirelire.svelte'
  import { avecBarre, cleDetail, ongletActif, periodeDe, periodeValide, vueDe } from './vues'

  let { section, id, requete, onmenu }: { section?: string; id?: string; requete?: string; onmenu: () => void } = $props()

  const vue = $derived(vueDe(section, id))
  const cle = $derived(vue === 'categorie' ? cleDetail(id) : undefined)
  const periode = $derived(vue === 'categorie' ? periodeDe(requete) : section === 'mois' ? periodeValide(id) : undefined)
  const pret = $derived(tirelire.donnees)
  const vide = $derived(tirelire.charge && !tirelire.donnees)
  const resume = $derived(tirelire.resume(periode))
  const detail = $derived(tirelire.detail && cle && tirelire.detail.category.key === cle && (!periode || tirelire.detail.period.id === periode || (tirelire.detail.period.start <= periode && periode <= tirelire.detail.period.end)) ? tirelire.detail : null)
  const part = $derived.by(() => {
    if (!resume || !cle) return null
    return cle === 'a_confirmer' ? resume.to_confirm.share_bp : (resume.categories.find((c) => c.key === cle)?.share_bp ?? null)
  })
  const moyenne = $derived(detail && cle && tirelire.historique ? moyenneAvant(tirelire.historique.periods, cle, detail.period.start) : null)

  function charger() {
    if (vue === 'accueil') {
      void tirelire.chargerResume(periode)
      if (!tirelire.periodes) void tirelire.chargerPeriodes()
      if (!tirelire.reglage) void tirelire.chargerReglage()
    } else if (vue === 'categorie' && cle) {
      void tirelire.chargerDetail(cle, periode)
      void tirelire.chargerResume(periode)
      if (!tirelire.historique) void tirelire.chargerHistorique()
    } else if (vue === 'evolution') void tirelire.chargerHistorique()
    else if (vue === 'abonnements') void tirelire.chargerAbonnements()
  }

  $effect(() => {
    const cleChargement = [vue, cle, periode, tirelire.version, pret].join()
    untrack(() => { if (pret && cleChargement) charger() })
  })

  $effect(() => {
    const ici = vue
    const ok = pret
    untrack(() => {
      if (ok && ici === 'questions') {
        void tirelire.chargerQuestions()
        if (!tirelire.derniere) void tirelire.chargerResume()
      }
      if (ici === 'reglages' && !tirelire.reglage) void tirelire.chargerReglage()
    })
  })

  onMount(() => { void tirelire.ouvrir() })
</script>

{#snippet erreur(titre: string, message: string, reessayer: () => void)}
  <section class="tir-etat" role="alert">
    <span class="tir-rond"><Icon name="alerte" size={22} /></span>
    <h2>{titre}</h2>
    <p class="tir-texte">{message}</p>
    <button class="tir-bouton tir-bouton--plein" onclick={reessayer}><Icon name="actualise" size={16} />Réessayer</button>
  </section>
{/snippet}

{#snippet attente(texte: string)}
  <div class="tir-etat"><Loader text={texte} /></div>
{/snippet}

<div class="tir" data-vue={vue}>
  <div class="tir-defile">
    {#if vue === 'import'}
      <TirelireImport {onmenu} {requete} />
    {:else if vue === 'reglages'}
      <TirelireReglages reglage={tirelire.reglage} />
    {:else if !tirelire.releves && tirelire.erreur}
      <header class="tir-tete"><button class="ib burger" onclick={onmenu} aria-label="Menu"><Icon name="menu" /></button><h1 class="tir-tete-texte">Tirelire</h1></header>
      {@render erreur('Tirelire ne répond pas', `${tirelire.erreur} Le reste de l’app fonctionne normalement.`, () => void tirelire.chargerReleves())}
    {:else if !tirelire.charge}
      {@render attente('Chargement de Tirelire…')}
    {:else if vide}
      <header class="tir-tete"><button class="ib burger" onclick={onmenu} aria-label="Menu"><Icon name="menu" /></button><h1 class="tir-tete-texte">Bienvenue</h1></header>
      <section class="tir-etat" aria-label="Premier lancement">
        <span class="tir-rond"><Icon name="tirelire" size={26} /></span>
        <h2>Aucune opération pour l’instant</h2>
        <p class="tir-texte" style:max-width="340px">Relie ta banque ou importe un relevé de compte PDF : Tirelire range chaque dépense dans sa catégorie et te demande seulement quand elle hésite.</p>
        <a class="tir-bouton tir-bouton--plein" href={hrefs.tirelire('import')}>Relier ma banque ou importer un relevé</a>
      </section>
    {:else if vue === 'questions'}
      <TirelireQuestions periode={tirelire.derniere} frequentes={tirelire.frequentes} />
    {:else if vue === 'evolution'}
      {#if tirelire.historique}<TirelireEvolution historique={tirelire.historique} categories={tirelire.categories} {onmenu} />
      {:else if tirelire.erreurHistorique}{@render erreur('Évolution indisponible', tirelire.erreurHistorique, charger)}
      {:else}{@render attente('Calcul de l’évolution…')}{/if}
    {:else if vue === 'abonnements'}
      {#if tirelire.abonnements}<TirelireAbonnements abonnements={tirelire.abonnements} categories={tirelire.categories} {onmenu} />
      {:else if tirelire.erreurAbonnements}{@render erreur('Abonnements indisponibles', tirelire.erreurAbonnements, charger)}
      {:else}{@render attente('Recherche des paiements réguliers…')}{/if}
    {:else if vue === 'categorie'}
      {#if detail}
        <TirelireCategorie {detail} {part} {moyenne} categories={tirelire.categories} occupe={tirelire.occupe} erreur={tirelire.erreurReponse}
          onreclasser={(o, c, p) => tirelire.reclasser(o, c, p)} />
      {:else if tirelire.detailAbsent}
        <section class="tir-etat" aria-label="Introuvable">
          <h2>Catégorie ou période introuvable</h2>
          <a class="tir-bouton tir-bouton--plein" href={hrefs.tirelire()}>Voir la période la plus récente</a>
        </section>
      {:else if tirelire.erreurDetail}{@render erreur('Opérations indisponibles', tirelire.erreurDetail, charger)}
      {:else}{@render attente('Chargement des opérations…')}{/if}
    {:else if resume?.period}
      {#key resume.period.id}
        <TirelireAccueil resume={{ ...resume, period: resume.period }} precedent={tirelire.precedent(resume)} periodes={tirelire.periodes} categories={tirelire.categories} reglage={tirelire.reglage} {onmenu} />
      {/key}
    {:else if tirelire.resumeAbsent}
      <section class="tir-etat" aria-label="Introuvable">
        <span class="tir-rond"><Icon name="calendar" size={22} /></span>
        <h2>Période introuvable</h2>
        <p class="tir-texte">Aucun relevé importé ne couvre cette période.</p>
        <a class="tir-bouton tir-bouton--plein" href={hrefs.tirelire()}>Voir la période la plus récente</a>
      </section>
    {:else if tirelire.erreurResume}
      {@render erreur('Dépenses indisponibles', tirelire.erreurResume, charger)}
    {:else}
      {@render attente('Calcul des dépenses…')}
    {/if}
  </div>
  {#if avecBarre(vue)}<TirelireBarre actif={ongletActif(vue)} />{/if}
</div>
