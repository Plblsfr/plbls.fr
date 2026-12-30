<script lang="ts">
  import { Alerte, Bouton, confirmer, EtatVide, Interrupteur } from '@plbls/ui-svelte'
  import { notify } from '$socle/lib/ui'
  import { requestAt } from '../../lib/api'
  import { avecPreuve } from '../../lib/preuve.svelte'
  import { bilanDe, FREQUENCES, frequenceDe, type Reglages, type Serveur } from './serveur'

  let { serveur, nom, relire }: { serveur: Serveur; nom: string; relire: () => Promise<void> } = $props()
  const uid = $props.id()
  const chemin = $derived(`/api/serveurs/${encodeURIComponent(serveur.uuid)}/menage`)
  const propre = (r: Reglages): Reglages => ({ ...r, frequency: frequenceDe(r.frequency) })
  // svelte-ignore state_referenced_locally
  let saisie = $state(propre(serveur.cleanup))
  let occupe = $state('')
  const change = $derived(JSON.stringify(saisie) !== JSON.stringify(propre(serveur.cleanup)))
  const enCours = $derived(serveur.runs[0]?.status === 'running')
  const quand = (d: string) => new Date(d).toLocaleString('fr-FR', { dateStyle: 'medium', timeStyle: 'short' })

  async function agir(cle: string, f: () => Promise<unknown>, fait: string) {
    occupe = cle
    try { await f(); notify.ok(fait); await relire() } catch (e) { notify.error(e, 'L’action n’a pas abouti. Réessaie.') } finally { occupe = '' }
  }
  async function lancer() {
    if (!(await confirmer({ titre: 'Faire le ménage maintenant ?', message: 'Docker supprime les conteneurs arrêtés de Coolify, les images inutilisées et le cache de construction. Les volumes et les réseaux ne sont pas touchés.', action: 'Faire le ménage' }))) return
    await agir('lancer', () => requestAt('', 'POST', chemin), 'Ménage demandé.')
  }
  async function enregistrer(e: SubmitEvent) {
    e.preventDefault()
    if (saisie.volumes && !serveur.cleanup.volumes && !(await confirmer({ titre: 'Supprimer aussi les volumes ?', message: 'À chaque ménage, Docker effacera pour toujours les données de tout service arrêté à ce moment-là.', action: 'Accepter la perte', destructif: true }))) return
    await agir('enregistrer', () => avecPreuve(() => requestAt('', 'PUT', chemin, $state.snapshot(saisie))), 'Ménage automatique enregistré.')
  }
</script>

<section class="ad-col" aria-labelledby="{uid}-h">
  <div class="ad-rang">
    <h2 class="ad-h ad-grow" id="{uid}-h">Ménage Docker {nom}</h2>
    <Bouton variante="contour" occupe={occupe === 'lancer' || enCours} disabled={!!occupe || enCours} onclick={lancer}>Faire le ménage</Bouton>
  </div>
  {#if serveur.cleanup.volumes}<Alerte ton="danger" titre="Le ménage automatique supprime les volumes">Si un service est arrêté quand il passe, ses données sont effacées. Coupe ce réglage ci-dessous.</Alerte>{/if}
  <form class="ad-carte pad ad-col" onsubmit={enregistrer}>
    <div class="ad-rang">
      <div class="plbls-field ad-grow">
        <label class="plbls-field__label" for="{uid}-f">Ménage automatique</label>
        <select class="plbls-select" id="{uid}-f" bind:value={saisie.frequency}>
          {#each FREQUENCES as [v, n] (v)}<option value={v}>{n}</option>{/each}
          {#if !FREQUENCES.some(([v]) => v === frequenceDe(serveur.cleanup.frequency))}<option value={serveur.cleanup.frequency}>Autre : {serveur.cleanup.frequency}</option>{/if}
        </select>
      </div>
      <div class="plbls-field ad-grow">
        <label class="plbls-field__label" for="{uid}-s">Si le disque est rempli à (%)</label>
        <input class="plbls-input" id="{uid}-s" type="number" min="1" max="99" required bind:value={saisie.threshold} disabled={saisie.always} />
      </div>
    </div>
    <Interrupteur bind:checked={saisie.always}>À chaque fois, même si le disque a de la place</Interrupteur>
    <Interrupteur bind:checked={saisie.networks}>Supprimer aussi les réseaux inutilisés</Interrupteur>
    <Interrupteur bind:checked={saisie.volumes}>Supprimer aussi les volumes inutilisés</Interrupteur>
    <div><Bouton type="submit" occupe={occupe === 'enregistrer'} disabled={!change || !!occupe}>Enregistrer</Bouton></div>
  </form>
  {#if serveur.runs.length}
    <ul class="ad-carte">{#each serveur.runs.slice(0, 5) as p (p.id)}<li class="ad-l"><span class="ad-pt" class:dgr={p.status === 'failed'} class:off={p.status === 'running'}></span><span class="t"><b>{quand(p.started_at)}</b><small>{bilanDe(p)}</small></span></li>{/each}</ul>
  {:else}<EtatVide icone="boite">Aucun ménage pour le moment.</EtatVide>{/if}
</section>
