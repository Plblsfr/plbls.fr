<script lang="ts">
  import { Icon, Attente } from '@plbls/ui-svelte'
  import { onMount, untrack } from 'svelte'
  import Entete from '../../components/Entete.svelte'
  import { garderPlace } from '../../lib/place.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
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
  import { avecBarre, cleDetail, hrefMois, ongletActif, periodeDe, periodeValide, vueDe } from './vues'

  let { section, id, requete }: { section?: string; id?: string; requete?: string } = $props()

  const vue = $derived(vueDe(section, id))
  const cle = $derived(vue === 'categorie' ? cleDetail(id) : undefined)
  const periode = $derived(vue === 'categorie' ? periodeDe(requete) : section === 'mois' ? periodeValide(id) : undefined)
  const titre = $derived(vue === 'reglages' ? 'Périodes' : vue === 'questions' ? 'À confirmer' : vue === 'categorie' ? 'Catégorie' : undefined)
  const retour = $derived(vue === 'reglages' ? { label: 'Retour', onclick: () => router.revenir(hrefs.tirelire()) } : titre ? { label: 'Retour au mois', href: hrefMois(periode), vers: hrefs.tirelire() } : undefined)
  const pret = $derived(tirelire.donnees)
  const vide = $derived(tirelire.charge && !tirelire.donnees)
  const resume = $derived(tirelire.resume(periode))
  const detail = $derived(tirelire.detail && cle && tirelire.detail.category.key === cle && (!periode || tirelire.detail.period.id === periode || (tirelire.detail.period.start <= periode && periode <= tirelire.detail.period.end)) ? tirelire.detail : null)
  const part = $derived.by(() => {
    if (!resume || !cle) return null
    return cle === 'a_confirmer' ? resume.to_confirm.share_bp : (resume.categories.find((c) => c.key === cle)?.share_bp ?? null)
  })
  const moyenne = $derived(detail && cle && tirelire.historique ? moyenneAvant(tirelire.historique.periods, cle, detail.period.start) : null)

  function charger(): Promise<unknown> {
    if (vue === 'accueil') return Promise.all([
      tirelire.chargerResume(periode),
      tirelire.periodes ? null : tirelire.chargerPeriodes(),
      tirelire.reglage ? null : tirelire.chargerReglage(),
    ])
    if (vue === 'categorie' && cle) return Promise.all([
      tirelire.chargerDetail(cle, periode),
      tirelire.chargerResume(periode),
      tirelire.historique ? null : tirelire.chargerHistorique(),
    ])
    if (vue === 'evolution') return tirelire.chargerHistorique()
    if (vue === 'abonnements') return tirelire.chargerAbonnements()
    return Promise.resolve()
  }

  $effect(() => {
    const cleChargement = [vue, cle, periode, tirelire.version, pret].join()
    untrack(() => { if (pret && cleChargement) void charger() })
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

<div class="tir" data-vue={vue}>
  <Entete {titre} {retour} />
  <div class="tir-defile" use:garderPlace>
    {#if vue === 'import'}
      <TirelireImport {requete} />
    {:else if vue === 'reglages'}
      <TirelireReglages reglage={tirelire.reglage} />
    {:else if !tirelire.donnees && !tirelire.charge}
      <Attente titre="Tirelire ne répond pas" texte="Ouverture de Tirelire…" erreur={tirelire.erreur || tirelire.erreurComptes} reessayer={() => tirelire.ouvrir()} />
    {:else if vide}
      <section class="tir-etat" aria-label="Premier lancement">
        <span class="tir-rond"><Icon name="tirelire" size={26} /></span>
        <h2>Aucune opération pour l’instant</h2>
        <p class="tir-texte" style:max-width="340px">Relie ta banque ou importe un relevé de compte PDF : Tirelire range chaque dépense dans sa catégorie et te demande seulement quand elle hésite.</p>
        <a class="tir-bouton tir-bouton--plein" href={hrefs.tirelire('import')}>Relier ma banque ou importer un relevé</a>
      </section>
    {:else if vue === 'questions'}
      <TirelireQuestions periode={tirelire.derniere} frequentes={tirelire.frequentes} />
    {:else if vue === 'evolution'}
      {#if tirelire.historique}<TirelireEvolution historique={tirelire.historique} categories={tirelire.categories} />
      {:else}<Attente titre="L’évolution ne s’affiche pas" texte="Calcul de l’évolution…" erreur={tirelire.erreurHistorique} reessayer={charger} />{/if}
    {:else if vue === 'abonnements'}
      {#if tirelire.abonnements}<TirelireAbonnements abonnements={tirelire.abonnements} categories={tirelire.categories} />
      {:else}<Attente titre="Les abonnements ne s’affichent pas" texte="Recherche des paiements réguliers…" erreur={tirelire.erreurAbonnements} reessayer={charger} />{/if}
    {:else if vue === 'categorie'}
      {#if detail}
        <TirelireCategorie {detail} {part} {moyenne} categories={tirelire.categories} occupe={tirelire.occupe} erreur={tirelire.erreurReponse}
          onreclasser={(o, c, p) => tirelire.reclasser(o, c, p)} />
      {:else if tirelire.detailAbsent}
        <section class="tir-etat" aria-label="Introuvable">
          <h2>Catégorie ou période introuvable</h2>
          <a class="tir-bouton tir-bouton--plein" href={hrefs.tirelire()}>Voir la période la plus récente</a>
        </section>
      {:else}<Attente titre="Les dépenses ne s’affichent pas" texte="Lecture des dépenses…" erreur={tirelire.erreurDetail} reessayer={charger} />{/if}
    {:else if resume?.period}
      {#key resume.period.id}
        <TirelireAccueil resume={{ ...resume, period: resume.period }} precedent={tirelire.precedent(resume)} periodes={tirelire.periodes} categories={tirelire.categories} reglage={tirelire.reglage} />
      {/key}
    {:else if tirelire.resumeAbsent}
      <section class="tir-etat" aria-label="Introuvable">
        <span class="tir-rond"><Icon name="calendar" size={22} /></span>
        <h2>Période introuvable</h2>
        <p class="tir-texte">Aucun relevé importé ne couvre cette période.</p>
        <a class="tir-bouton tir-bouton--plein" href={hrefs.tirelire()}>Voir la période la plus récente</a>
      </section>
    {:else}
      <Attente titre="Les dépenses ne s’affichent pas" texte="Calcul des dépenses…" erreur={tirelire.erreurResume} reessayer={charger} />
    {/if}
  </div>
  {#if avecBarre(vue)}<TirelireBarre actif={ongletActif(vue)} />{/if}
</div>
