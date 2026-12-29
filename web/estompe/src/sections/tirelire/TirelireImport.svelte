<script lang="ts">
  import { app } from '../../lib/store.svelte'
  import { Attente, BoutonFichier, BoutonIcone, Icon, Loader, confirmer } from '@plbls/ui-svelte'
  import { hrefs } from '../../lib/route.svelte'
  import type { Releve } from './api'
  import { retourDe } from './banque'
  import { bilan, parGravite } from './envoi'
  import { instant, intervalle, pluriel } from './formats'
  import TirelireBanque from './TirelireBanque.svelte'
  import TirelireFichier from './TirelireFichier.svelte'
  import TirelireSuite from './TirelireSuite.svelte'
  import { tirelire } from './tirelire.svelte'

  let { requete }: { requete?: string } = $props()
  const retour = $derived(retourDe(requete))

  let survol = $state(false)
  let suppression = $state<number | null>(null)
  const b = $derived(bilan(tirelire.issues))
  const issues = $derived(parGravite(tirelire.issues))
  const liaisons = $derived(tirelire.liaisons)
  const depart = $derived(!!liaisons?.enabled && !liaisons.links.length)
  const seul = $derived(!!liaisons && !liaisons.enabled && !liaisons.links.length)
  const nomReleve = (r: Pick<Releve, 'number' | 'year'>) => `Relevé n° ${r.number} de ${r.year}`

  function envoyer(fichiers: File[]) {
    const max = app.tirelireMe?.limits
    if (max && fichiers.length && !tirelire.envoi) void tirelire.importer(fichiers, max)
  }

  function deposer(e: DragEvent) {
    e.preventDefault()
    survol = false
    envoyer([...(e.dataTransfer?.files ?? [])])
  }

  async function supprimer(r: Releve) {
    const ok = await confirmer({
      titre: `Supprimer le ${nomReleve(r).toLowerCase()} ?`,
      message: `${pluriel(r.operations, 'opération sera supprimée', 'opérations seront supprimées')} avec lui. Le même PDF pourra être importé de nouveau.`,
      action: 'Supprimer',
      destructif: true,
    })
    if (!ok) return
    suppression = r.id
    try { await tirelire.supprimer(r.id) } finally { suppression = null }
  }
</script>

{#snippet choisir()}
  <BoutonFichier bloc={depart} variante={seul ? 'plein' : 'contour'} accept="application/pdf,.pdf" multiple occupe={tirelire.envoi} onfichiers={envoyer}>{tirelire.envoi ? 'Envoi en cours…' : 'Importer un relevé PDF'}</BoutonFichier>
  <p class="tir-note">Plusieurs fichiers à la fois, 8 Mo au plus chacun. Un relevé déjà importé n’est jamais compté deux fois.</p>
{/snippet}

<header class="tir-intro">
  <p class="tir-texte">{liaisons?.enabled || liaisons?.links.length ? 'Relie ta banque, ou importe tes relevés PDF du Crédit Mutuel de Bretagne.' : 'Importe tes relevés PDF du Crédit Mutuel de Bretagne.'}</p>
</header>

<div class="tir-corps tir-etroit" role="group" aria-label="Importer" ondragover={(e) => { e.preventDefault(); survol = true }} ondragleave={() => (survol = false)} ondrop={deposer}>
  <TirelireBanque {retour} secondaire={issues.length > 0} fichier={choisir} />

  {#if liaisons && !depart}
    <section class="tir-depot" class:tir-depot--survol={survol} aria-label="Dépôt de fichiers">
      <span class="tir-rond tir-souris"><Icon name="envoie" size={22} /></span>
      <h2 class="tir-titre tir-souris" style:font-size="18px">Déposer des relevés PDF</h2>
      {@render choisir()}
    </section>
  {/if}

  {#if tirelire.envoi}<div class="tir-etat" style:padding="16px"><Loader text="Envoi et contrôle des relevés…" /></div>{/if}

  {#if issues.length && !tirelire.envoi}
    <h2 class="tir-titre" style:font-size="18px" style:padding-top="8px">{pluriel(issues.length, 'fichier traité', 'fichiers traités')}</h2>
    <ul class="tir-bilan" aria-label="Bilan de l’import">
      {#if b.importes}<li class="tir-etq tir-etq--ok">{pluriel(b.importes, 'importé', 'importés')}</li>{/if}
      {#if b.deja}<li class="tir-etq">{b.deja} déjà {b.deja > 1 ? 'importés' : 'importé'}</li>{/if}
      {#if b.refuses}<li class="tir-etq tir-etq--danger">{pluriel(b.refuses, 'refusé', 'refusés')}</li>{/if}
    </ul>
    {#if tirelire.questionsImport || b.importes}<TirelireSuite questions={tirelire.questionsImport} />{/if}
    {#each issues as issue (issue)}
      <TirelireFichier {issue} occupe={tirelire.envoi} onfichiers={envoyer} onretry={tirelire.peutReessayer(issue) ? () => void tirelire.reessayer(issue) : undefined} />
    {/each}
  {/if}

  {#if !depart || tirelire.releves?.length !== 0}
    <section class="tir-carte" aria-label="Relevés importés">
      <h2>Relevés importés{#if tirelire.releves}<span class="tir-note" style:margin-left="8px">{tirelire.releves.length}</span>{/if}</h2>
      {#if tirelire.erreurSuppression}<p class="tir-alerte" role="alert"><Icon name="alerte" size={18} />{tirelire.erreurSuppression}</p>{/if}
      {#if !tirelire.releves}
        <Attente texte="Lecture de tes relevés…" erreur={tirelire.erreur} reessayer={() => tirelire.chargerReleves()} />
      {:else if !tirelire.releves.length}
        <p class="tir-note">Aucun relevé importé pour l’instant.</p>
      {:else}
        <ul class="tir-releves">
          {#each tirelire.releves as r (r.id)}
            <li>
              <div><span class="tir-fort">{nomReleve(r)}</span><span class="tir-note">{intervalle(r.from, r.to)} · {pluriel(r.operations, 'opération', 'opérations')} · importé le {instant(r.imported_at)}</span></div>
              <BoutonIcone icone="corbeille" class="tir-danger" disabled={suppression !== null} onclick={() => void supprimer(r)} label="Supprimer le {nomReleve(r).toLowerCase()}" titre="Supprimer" />
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  {/if}

  <p class="tir-pied" style:padding="0 4px"><a href={hrefs.tirelire('reglages')}>Réglage des périodes</a></p>
</div>
