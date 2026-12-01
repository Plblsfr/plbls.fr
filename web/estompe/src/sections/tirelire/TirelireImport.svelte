<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import Loader from '../../components/Loader.svelte'
  import { confirmer } from '../../lib/confirm.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import type { Releve } from './api'
  import { retourDe } from './banque'
  import { bilan, parGravite } from './envoi'
  import { instant, intervalle, pluriel } from './formats'
  import TirelireBanque from './TirelireBanque.svelte'
  import TirelireFichier from './TirelireFichier.svelte'
  import { tirelire } from './tirelire.svelte'

  let { onmenu, requete }: { onmenu?: () => void; requete?: string } = $props()
  const retour = $derived(retourDe(requete))

  let champ = $state<HTMLInputElement>()
  let survol = $state(false)
  let suppression = $state<number | null>(null)
  const b = $derived(bilan(tirelire.issues))
  const issues = $derived(parGravite(tirelire.issues))
  const nomReleve = (r: Pick<Releve, 'number' | 'year'>) => `Relevé n° ${r.number} de ${r.year}`

  function envoyer(liste: FileList | null | undefined) {
    const fichiers = [...(liste ?? [])]
    if (fichiers.length) void tirelire.importer(fichiers)
    if (champ) champ.value = ''
  }

  function deposer(e: DragEvent) {
    e.preventDefault()
    survol = false
    if (!tirelire.envoi) envoyer(e.dataTransfer?.files)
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

<header class="tir-tete-bloc">
  <div class="tir-tete-ligne">
    {#if onmenu}<button class="ib burger" onclick={onmenu} aria-label="Menu"><Icon name="menu" /></button>{/if}
    <h1 class="tir-titre">Importer</h1>
  </div>
  <p class="tir-note" style:font-size="14px">Ta banque par Enable Banking, ou tes relevés de compte PDF du Crédit Mutuel de Bretagne</p>
</header>

<div class="tir-corps tir-etroit">
  <TirelireBanque {retour} />

  <section class="tir-depot" class:tir-depot--survol={survol} aria-label="Dépôt de fichiers" role="group"
    ondragover={(e) => { e.preventDefault(); survol = true }} ondragleave={() => (survol = false)} ondrop={deposer}>
    <span class="tir-rond"><Icon name="envoie" size={22} /></span>
    <h2 class="tir-titre" style:font-size="18px">Déposer des relevés PDF</h2>
    <p class="tir-note">Plusieurs fichiers à la fois, 8 Mo au plus chacun. Un relevé déjà importé n’est jamais compté deux fois.</p>
    <button class="tir-bouton tir-bouton--plein" disabled={tirelire.envoi} onclick={() => champ?.click()}>{tirelire.envoi ? 'Envoi en cours…' : 'Choisir des fichiers'}</button>
    <input bind:this={champ} class="v-sr" type="file" accept="application/pdf,.pdf" multiple tabindex="-1" aria-label="Relevés PDF à importer" onchange={(e) => envoyer(e.currentTarget.files)} />
  </section>

  {#if tirelire.envoi}<div class="tir-etat" style:padding="16px"><Loader text="Envoi et contrôle des relevés…" /></div>{/if}

  {#if issues.length && !tirelire.envoi}
    <h2 class="tir-titre" style:font-size="18px" style:padding-top="8px">{pluriel(issues.length, 'fichier traité', 'fichiers traités')}</h2>
    <ul class="tir-bilan" aria-label="Bilan de l’import">
      {#if b.importes}<li class="tir-etq tir-etq--ok">{pluriel(b.importes, 'importé', 'importés')}</li>{/if}
      {#if b.deja}<li class="tir-etq">{b.deja} déjà {b.deja > 1 ? 'importés' : 'importé'}</li>{/if}
      {#if b.refuses}<li class="tir-etq tir-etq--danger">{pluriel(b.refuses, 'refusé', 'refusés')}</li>{/if}
    </ul>
    {#if tirelire.questionsImport}
      <a class="tir-confirmer" href={hrefs.tirelire('questions')}>
        <span class="tir-hachure" aria-hidden="true"></span>
        <span class="tir-confirmer-texte"><span class="tir-fort">{pluriel(tirelire.questionsImport, 'opération à confirmer', 'opérations à confirmer')}</span><span class="tir-note">Tirelire n’a pas su les classer seule</span></span>
        <span class="tir-confirmer-action">Répondre</span>
      </a>
    {:else if b.importes}
      <a class="tir-bouton tir-bouton--plein" href={hrefs.tirelire()}>Voir le mois</a>
    {/if}
    {#each issues as issue (issue)}
      <TirelireFichier {issue} occupe={tirelire.envoi} onretry={tirelire.peutReessayer(issue) ? () => void tirelire.reessayer(issue) : undefined} />
    {/each}
  {/if}

  <section class="tir-carte" aria-label="Relevés importés">
    <h2>Relevés importés{#if tirelire.releves}<span class="tir-note" style:margin-left="8px">{tirelire.releves.length}</span>{/if}</h2>
    {#if tirelire.erreurSuppression}<p class="tir-alerte" role="alert"><Icon name="alerte" size={18} />{tirelire.erreurSuppression}</p>{/if}
    {#if !tirelire.releves}
      {#if tirelire.erreur}
        <p class="tir-alerte" role="alert"><Icon name="alerte" size={18} />{tirelire.erreur}</p>
        <button class="tir-bouton" onclick={() => void tirelire.chargerReleves()}>Réessayer</button>
      {:else}
        <Loader />
      {/if}
    {:else if !tirelire.releves.length}
      <p class="tir-note">Aucun relevé importé pour l’instant.</p>
    {:else}
      <ul class="tir-releves">
        {#each tirelire.releves as r (r.id)}
          <li>
            <div><span class="tir-fort">{nomReleve(r)}</span><span class="tir-note">{intervalle(r.from, r.to)} · {pluriel(r.operations, 'opération', 'opérations')} · importé le {instant(r.imported_at)}</span></div>
            <button class="tir-ib tir-bouton--danger" disabled={suppression !== null} onclick={() => void supprimer(r)} aria-label="Supprimer le {nomReleve(r).toLowerCase()}" title="Supprimer"><Icon name="corbeille" size={18} /></button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <p class="tir-pied" style:padding="0 4px"><a href={hrefs.tirelire('reglages')}>Réglage des périodes</a></p>
</div>
