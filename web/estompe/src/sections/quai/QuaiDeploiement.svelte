<script lang="ts">
  import { untrack } from 'svelte'
  import { confirmer } from '../../lib/confirm.svelte'
  import { notify } from '../../lib/ui'
  import { duree, etapes, heure, lignesJournal, nomDeploiement, peutAnnuler, quaiApi, resultatInfo, versionPrecedente, type Deploiement, type DroitsQuai } from './quai'
  import { SuiviDeploiement } from './quai.svelte'

  let { deploiement, historique, drainage, droits, onfin }: { deploiement: Deploiement; historique: Deploiement[]; drainage?: number; droits: DroitsQuai; onfin: (d: Deploiement) => void } = $props()

  const suivi = new SuiviDeploiement()
  let annulation = $state(false)
  let maintenant = $state(new Date())

  const service = $derived(deploiement.service)
  const id = $derived(deploiement.id)
  $effect(() => {
    const [s, n] = [service, id]
    untrack(() => void suivi.suivre(s, n))
    return () => suivi.arreter()
  })
  $effect(() => {
    const fin = suivi.fin
    if (fin) untrack(() => onfin(fin))
  })
  $effect(() => {
    if (deploiement.result !== 'running' || suivi.fin) return
    const t = setInterval(() => (maintenant = new Date()), 1000)
    return () => clearInterval(t)
  })

  const d = $derived(suivi.fin ?? deploiement)
  const precedente = $derived(versionPrecedente(historique, d))
  const liste = $derived(etapes(d, suivi.evenements, drainage))
  const lignes = $derived(lignesJournal(suivi.evenements))
  const resultat = $derived(resultatInfo(d.result))
  const bleuVert = $derived(d.strategy === 'bleu-vert')
  const reprise = $derived(d.kind === 'takeover')
  const ancienne = $derived(reprise ? 'Dokploy' : 'Ancienne')

  let journal = $state<HTMLElement>()
  $effect(() => {
    lignes.length
    if (journal) journal.scrollTop = journal.scrollHeight
  })

  async function annuler() {
    const ok = await confirmer({ titre: `Annuler ${reprise ? 'la reprise' : 'le déploiement'} de ${d.tag} ?`, message: reprise ? 'Le conteneur de Quai est supprimé ; le conteneur Dokploy n’est pas touché, ou il est redémarré.' : 'Le nouveau conteneur est supprimé ; la version en place n’est pas touchée.', action: reprise ? 'Annuler la reprise' : 'Annuler le déploiement', destructif: true })
    if (!ok) return
    annulation = true
    try { await quaiApi.annuler(d.service, d.id); notify.ok('Annulation demandée.') } catch (e) { notify.error(e, 'Le déploiement n’a pas pu être annulé') } finally { annulation = false }
  }
</script>

<section aria-labelledby="qa-titre-direct" class="qa-carte qa-direct">
  <div class="qa-direct-tete">
    <div>
      <h2 id="qa-titre-direct" class="v-titre qa-moyen">{reprise ? `Dokploy → ${d.tag}` : precedente && precedente !== d.tag ? `${precedente} → ${d.tag}` : d.tag}</h2>
      <p class="v-note">{nomDeploiement(d)} lancé par {d.author.name || d.author.sub} à {heure(d.started_at)} · {duree(d.started_at, d.finished_at, maintenant)}</p>
    </div>
    <span class="v-tag {resultat.tone}">{resultat.label}</span>
    {#if droits.piloter && peutAnnuler(d)}
      <button class="plbls-button plbls-button--compact plbls-button--contour" disabled={annulation} onclick={() => void annuler()}>{reprise ? 'Annuler la reprise' : 'Annuler le déploiement'}</button>
    {/if}
  </div>

  <ol class="qa-etapes">
    {#each liste as e (e.id)}
      <li class="qa-etape qa-etape--{e.statut}" aria-current={e.statut === 'cours' ? 'step' : undefined}>
        <span class="v-mono">{e.n}</span>
        <strong>{e.nom}</strong>
        <span class="qa-petit-texte">{e.detail}</span>
      </li>
    {/each}
  </ol>

  {#if bleuVert}
    <div class="qa-trafic">
      <div class="qa-trafic-tete v-note"><span>Trafic</span><span>{d.switched ? 'Bascule faite' : 'Bascule à la fin des contrôles de santé'}</span></div>
      <div class="qa-barre">
        {#if d.switched}
          <div class="qa-barre-active">Nouvelle · {d.tag} · tout le trafic</div>
          {#if precedente && d.result === 'running' && !reprise}<div class="qa-barre-attente">Ancienne · {precedente} · drainage</div>{/if}
        {:else}
          <div class="qa-barre-active">{ancienne}{precedente && !reprise ? ` · ${precedente}` : ''} · tout le trafic</div>
          <div class="qa-barre-attente">Nouvelle · {d.tag} · {d.result === 'running' ? 'en contrôle' : resultat.label.toLocaleLowerCase('fr')}</div>
        {/if}
      </div>
      <p class="v-note">{reprise ? 'Le conteneur Dokploy est arrêté (pas supprimé) après la bascule. Si le conteneur de Quai échoue, il est supprimé : celui de Dokploy n’a jamais été touché.' : 'Si la nouvelle version échoue, elle est supprimée : l’ancienne n’a jamais été touchée.'}</p>
    </div>
  {:else if reprise}
    <p class="v-note">Reprise en recréation : le conteneur Dokploy est arrêté (pas supprimé) avant le démarrage de celui de Quai, la coupure est assumée. En cas d’échec, il est redémarré.</p>
  {:else}
    <p class="v-note">Recréation : l’ancien conteneur est arrêté avant le démarrage du nouveau, la coupure est assumée. En cas d’échec, l’ancien est redémarré.</p>
  {/if}

  {#if d.message && d.result !== 'running'}<p class="v-note" class:qa-rouge={d.result === 'failed'}>{d.message}</p>{/if}

  <div class="qa-console" bind:this={journal} role="log" aria-label="Journal du déploiement">
    {#each lignes as l (l.seq)}
      <div class="qa-console-ligne qa-console-ligne--{l.tone}"><span class="qa-console-heure">{l.heure}</span> {l.texte}</div>
    {:else}
      <div class="qa-console-heure">{suivi.enCours ? 'En attente des premiers évènements…' : 'Aucun évènement.'}</div>
    {/each}
  </div>
  {#if suivi.coupe && !suivi.fin}
    <p class="v-note qa-rouge">{suivi.coupe} <button class="plbls-button plbls-button--lien" onclick={() => void suivi.suivre(d.service, d.id)}>Reprendre</button></p>
  {/if}
</section>

<style>
  .qa-direct { display: flex; flex-direction: column; gap: 22px; }
  .qa-direct-tete { display: flex; flex-wrap: wrap; gap: var(--espace-3); justify-content: space-between; align-items: center; }
  .qa-direct-tete > div { flex: 1 1 240px; }
  .qa-direct-tete p { margin: 4px 0 0; }
  .qa-etapes { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(120px, 1fr)); gap: var(--espace-2); }
  .qa-etape { display: flex; flex-direction: column; gap: 4px; padding: 12px 14px; border-radius: var(--r); background: var(--papier-2); color: var(--encre-2); font-size: 14px; }
  .qa-petit-texte { font-size: 12px; overflow-wrap: anywhere; }
  .qa-etape--fait { background: var(--ok-fond); color: var(--ok); }
  .qa-etape--cours { background: var(--rose-doux); color: var(--rose-texte); outline: 2px solid var(--rose-fonce); }
  .qa-etape--echec { background: var(--danger-fond); color: var(--danger); }
  .qa-etape--saute { opacity: 0.6; }
  .qa-trafic { display: flex; flex-direction: column; gap: 10px; }
  .qa-trafic p { margin: 0; }
  .qa-trafic-tete { display: flex; justify-content: space-between; gap: var(--espace-2); flex-wrap: wrap; }
  .qa-barre { display: flex; flex-wrap: wrap; min-height: 44px; border-radius: var(--r-s); overflow: hidden; font-size: 13px; font-weight: 600; }
  .qa-barre > div { display: flex; align-items: center; padding: 8px 14px; }
  .qa-barre-active { flex: 1 1 200px; background: var(--encre); color: var(--papier); }
  .qa-barre-attente { flex: 0 1 220px; background: var(--rose-doux); color: var(--rose-texte); }
  :global(.qa-rouge) { color: var(--danger); }
  .qa-console { max-height: 320px; overflow: auto; padding: 16px 18px; border-radius: var(--r); background: var(--dock-fond); color: var(--dock-texte); font-family: var(--f-mono); font-size: 12.5px; line-height: 1.7; }
  .qa-console-ligne { white-space: pre-wrap; overflow-wrap: anywhere; }
  .qa-console-heure { opacity: 0.6; }
  .qa-console-ligne--dgr { color: color-mix(in srgb, var(--danger) 55%, var(--dock-texte)); }
  .qa-console-ligne--att { color: color-mix(in srgb, var(--attention) 50%, var(--dock-texte)); }
  .qa-console-ligne--ok { color: color-mix(in srgb, var(--ok) 50%, var(--dock-texte)); }
</style>
