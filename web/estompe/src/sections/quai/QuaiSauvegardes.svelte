<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import Loader from '../../components/Loader.svelte'
  import Modal from '../../components/Modal.svelte'
  import { confirmer } from '../../lib/confirm.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { notify } from '../../lib/ui'
  import QuaiRestauration from './QuaiRestauration.svelte'
  import {
    contenuCible, dateHeure, detailExecution, duree, echecsExecution, enActivite, etatCible, integrite, ligneDestination, nomGenreCible, nomGenreElement, planificationLisible, quaiApi,
    resultatSauvegarde, retentionLisible, taille, texteActivite, type CibleSauvegarde, type DroitsQuai, type Execution, type Instantane, type Restauration, type ResumeSauvegardes,
  } from './quai'

  let { droits }: { droits: DroitsQuai } = $props()

  const PAGE = 20
  let resume = $state.raw<ResumeSauvegardes | null>(null)
  let instantanes = $state.raw<Instantane[]>([])
  let executions = $state.raw<Execution[]>([])
  let suiteExecutions = $state<number | null>(null)
  let pagesEnPlus = false
  let restaurations = $state.raw<Restauration[]>([])
  let suiteRestaurations = $state<number | null>(null)
  let failed = $state(false)
  let busy = $state('')
  let filtre = $state('')
  let tout = $state(false)
  let choixLancement = $state(false)
  let vueInstantane = $state.raw<Instantane | null>(null)
  let vueExecution = $state.raw<Execution | null>(null)
  let aRestaurer = $state.raw<Instantane | null>(null)

  const cibles = $derived(resume?.targets ?? [])
  const configuree = $derived(!!resume?.destination.configured)
  const actif = $derived(enActivite(resume) || restaurations.some((r) => r.result === 'running'))
  const filtres = $derived(filtre ? instantanes.filter((s) => s.target === filtre) : instantanes)
  const affiches = $derived(tout ? filtres : filtres.slice(0, PAGE))
  const nomsCibles = $derived([...new Set([...cibles.map((c) => c.name), ...instantanes.map((s) => s.target)])].toSorted())

  async function load() {
    try {
      const [r, s, e, x] = await Promise.all([
        quaiApi.sauvegardes(),
        quaiApi.instantanes().catch(() => ({ snapshots: [] as Instantane[] })),
        quaiApi.executions().catch(() => ({ runs: [] as Execution[], next: null })),
        quaiApi.restaurations().catch(() => ({ restores: [] as Restauration[], next: null })),
      ])
      resume = r
      instantanes = s.snapshots
      const plusAncienne = e.runs.at(-1)?.id ?? 0
      const anciennes = pagesEnPlus ? executions.filter((h) => h.id < plusAncienne) : []
      executions = [...e.runs, ...anciennes]
      if (!pagesEnPlus) suiteExecutions = e.next
      restaurations = x.restores
      suiteRestaurations = x.next
      if (vueExecution) vueExecution = executions.find((h) => h.id === vueExecution?.id) ?? vueExecution
      if (vueInstantane) vueInstantane = instantanes.find((h) => h.id === vueInstantane?.id) ?? vueInstantane
      failed = false
    } catch (e) { failed = true; notify.error(e, 'Les backups sont indisponibles') }
  }
  $effect(() => { void load() })
  $effect(() => {
    if (!actif) return
    const minuterie = setTimeout(() => void load(), 4000)
    return () => clearTimeout(minuterie)
  })

  async function lancer(c: CibleSauvegarde) {
    busy = `l${c.id}`
    try {
      const { run } = await quaiApi.lancerCible(c.id)
      choixLancement = false
      notify.ok(`Backup de ${c.name} lancé.`)
      executions = [run, ...executions.filter((h) => h.id !== run.id)]
      await load()
    } catch (e) { notify.error(e, 'Le backup n’a pas pu être lancé') } finally { busy = '' }
  }

  function lancerUn() {
    if (cibles.length === 1) void lancer(cibles[0])
    else choixLancement = true
  }

  async function verifier(s: Instantane) {
    busy = `v${s.id}`
    try {
      await quaiApi.verifier(s.id)
      notify.ok(`Vérification de ${s.id} lancée : chaque bloc est téléchargé et déchiffré.`)
      await load()
    } catch (e) { notify.error(e, 'La vérification n’a pas pu être lancée') } finally { busy = '' }
  }

  async function relire() {
    const ok = await confirmer({ titre: 'Relire l’index des instantanés ?', message: 'Quai relit la liste des instantanés dans le dépôt S3, qui fait foi. L’état de vérification des instantanés déjà connus est gardé.', action: 'Relire le dépôt' })
    if (!ok) return
    busy = 'relire'
    try {
      const r = await quaiApi.relireInstantanes()
      notify.ok(`${r.snapshots} ${r.snapshots > 1 ? 'instantanés' : 'instantané'} dans le dépôt.`)
      await load()
    } catch (e) { notify.error(e, 'L’index n’a pas pu être relu') } finally { busy = '' }
  }

  async function plusExecutions() {
    if (!suiteExecutions) return
    try {
      const p = await quaiApi.executions(undefined, suiteExecutions)
      executions = [...executions, ...p.runs.filter((n) => !executions.some((h) => h.id === n.id))]
      suiteExecutions = p.next
      pagesEnPlus = true
    } catch (e) { notify.error(e, 'La suite de l’historique est indisponible') }
  }

  async function plusRestaurations() {
    if (!suiteRestaurations) return
    try {
      const p = await quaiApi.restaurations(suiteRestaurations)
      restaurations = [...restaurations, ...p.restores.filter((n) => !restaurations.some((h) => h.id === n.id))]
      suiteRestaurations = p.next
    } catch (e) { notify.error(e, 'La suite des restaurations est indisponible') }
  }

  async function ouvrirExecution(id: number) {
    try { vueExecution = await quaiApi.execution(id) } catch (e) { notify.error(e, 'Cette exécution n’a pas pu être lue') }
  }

  function restaurationLancee(r: Restauration) {
    aRestaurer = null
    restaurations = [r, ...restaurations.filter((x) => x.id !== r.id)]
    void load()
  }
</script>

<div class="film-page qa-page qa-sauvegardes">
  <a class="qa-retour" href={hrefs.quai()}>← Vue d’ensemble</a>
  {#if !resume}
    {#if failed}
      <div class="v-empty"><Icon name="alerte" size={28} /><p class="v-note">Les backups n’ont pas pu être lus.</p><button class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => void load()}>Réessayer</button></div>
    {:else}
      <Loader />
    {/if}
  {:else}
    <header class="qa-tete">
      <div class="qa-tete-texte">
        <h2 class="v-titre qa-grand">Backups</h2>
        <p class="qa-sous">{ligneDestination(resume.destination, resume.total_size)}</p>
      </div>
      <div class="qa-actions">
        {#if droits.administrer}<a class="plbls-button plbls-button--contour" href={hrefs.quai('backups', 'reglages')}><Icon name="reglages" size={16} /> Réglages</a>{/if}
        {#if droits.piloter && configuree}
          <button class="plbls-button plbls-button--contour" disabled={!!busy || actif} onclick={() => void relire()}><Icon name="actualise" size={16} /> Relire le dépôt</button>
          {#if cibles.length}<button class="plbls-button" disabled={!!busy || actif} onclick={lancerUn}>Lancer un backup</button>{/if}
        {/if}
      </div>
    </header>

    {#if !configuree}
      <div class="qa-bandeau qa-bandeau--att">
        <Icon name="alerte" size={20} />
        <div class="grow">Aucune destination S3 : configurez-la{droits.administrer ? '' : ' (quai:admin)'} pour que les cibles soient sauvegardées.</div>
        {#if droits.administrer}<a href={hrefs.quai('backups', 'reglages')}>Configurer</a>{/if}
      </div>
    {/if}

    {#if resume.activity}
      <div class="qa-bandeau" role="status">
        <span class="qa-pastille qa-pastille--att qa-pulse" aria-hidden="true"></span>
        <div class="grow">{texteActivite(resume.activity)}. Une seule opération de backup à la fois ; l’écran se met à jour tout seul.</div>
      </div>
    {/if}

    <section aria-labelledby="qa-titre-cibles" class="qa-bloc">
      <h3 id="qa-titre-cibles" class="v-titre qa-moyen">Cibles</h3>
      {#if !cibles.length}
        <p class="v-note">Aucune cible.{droits.administrer ? ' Ajoutez-en une dans les réglages.' : ''}</p>
      {:else}
        <div class="qa-cibles">
          {#each cibles as c (c.id)}
            {@const etat = etatCible(c)}
            {@const echecs = echecsExecution(c.last_run)}
            <article class="qa-carte qa-cible">
              <div class="qa-cible-tete">
                <h4 class="v-titre qa-petit-titre">{c.name}</h4>
                <span class="v-tag {etat.tone}">{etat.label}</span>
              </div>
              <div class="qa-petit">{nomGenreCible(c.kind)}{c.enabled ? '' : ' · désactivée'}</div>
              <p class="qa-cible-texte">{contenuCible(c)}</p>
              {#each echecs as m (m)}<p class="qa-cible-texte qa-rouge">{m}</p>{/each}
              <div class="v-mono qa-petit">{planificationLisible(c.schedule)}</div>
              <div class="qa-cible-texte">Rétention : {retentionLisible(c.retention)}</div>
              <dl class="qa-cible-def">
                <dt>Dernier instantané</dt><dd>{c.last_snapshot ? `${dateHeure(c.last_snapshot.date)} · ${taille(c.last_snapshot.total_size)}` : 'aucun'}</dd>
                <dt>Prochaine échéance</dt><dd>{c.next_run_at ? dateHeure(c.next_run_at) : c.enabled ? 'aucune' : 'désactivée'}</dd>
              </dl>
              <div class="qa-cible-pied">
                {#if c.last_run}<button class="plbls-button plbls-button--compact plbls-button--discret" onclick={() => void ouvrirExecution(c.last_run?.id ?? 0)}>Dernière exécution</button>{/if}
                {#if droits.piloter && configuree}<button class="plbls-button plbls-button--compact plbls-button--contour" disabled={!!busy || actif} onclick={() => void lancer(c)}>Lancer</button>{/if}
              </div>
            </article>
          {/each}
        </div>
      {/if}
      <p class="v-note">Vérification complète planifiée du dernier instantané de chaque cible : {planificationLisible(resume.verify_schedule).toLocaleLowerCase('fr')}{resume.next_verify_at ? `, prochaine le ${dateHeure(resume.next_verify_at)}` : ''}.</p>
    </section>

    <section aria-labelledby="qa-titre-instantanes" class="qa-bloc">
      <div class="qa-bloc-tete">
        <h3 id="qa-titre-instantanes" class="v-titre qa-moyen">Instantanés récents</h3>
        {#if nomsCibles.length > 1}
          <label class="qa-filtre">Cible
            <select class="plbls-select" bind:value={filtre}>
              <option value="">toutes</option>
              {#each nomsCibles as n (n)}<option value={n}>{n}</option>{/each}
            </select>
          </label>
        {/if}
      </div>
      {#if !filtres.length}
        <p class="v-note">Aucun instantané.</p>
      {:else}
        <div class="qa-table-cadre">
          <table class="qa-table qa-instantanes">
            <thead><tr><th scope="col">Date</th><th scope="col">Cible</th><th scope="col">Taille</th><th scope="col">Intégrité</th><th scope="col"><span class="plbls-sr-only">Actions</span></th></tr></thead>
            <tbody>
              {#each affiches as s (s.id)}
                {@const i = integrite(s)}
                <tr>
                  <td class="v-mono qa-nowrap">{dateHeure(s.date)}</td>
                  <td>{s.target}<div class="qa-petit">{s.elements.length} {s.elements.length > 1 ? 'éléments' : 'élément'}</div></td>
                  <td class="v-mute">{taille(s.total_size)}<div class="qa-petit">{taille(s.uploaded_size)} envoyés</div></td>
                  <td><span class="qa-etat"><span class="qa-pastille qa-pastille--{i.tone}" aria-hidden="true"></span>{i.label}</span></td>
                  <td class="qa-droite">
                    <div class="qa-boutons">
                      <button class="plbls-button plbls-button--compact plbls-button--discret" onclick={() => (vueInstantane = s)}>Éléments</button>
                      {#if droits.piloter}<button class="plbls-button plbls-button--compact plbls-button--contour" disabled={!!busy || actif} onclick={() => void verifier(s)}>Vérifier</button>{/if}
                      {#if droits.administrer}<button class="plbls-button plbls-button--compact plbls-button--contour" disabled={actif} onclick={() => (aRestaurer = s)}>Restaurer…</button>{/if}
                    </div>
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if !tout && filtres.length > PAGE}<button class="plbls-button plbls-button--compact plbls-button--discret" onclick={() => (tout = true)}>Afficher les {filtres.length - PAGE} autres</button>{/if}
      {/if}
      <p class="v-note">Une restauration demande quai:admin et deux confirmations ; elle peut aller vers une copie (base ou volume neuf) sans toucher à l’original. La clé maîtresse du coffre n’est jamais envoyée : gardez sa copie de secours hors du VPS, comme celle de la clé de backup.</p>
    </section>

    <section aria-labelledby="qa-titre-executions" class="qa-bloc">
      <h3 id="qa-titre-executions" class="v-titre qa-moyen">Exécutions</h3>
      {#if !executions.length}
        <p class="v-note">Aucune exécution.</p>
      {:else}
        <div class="qa-table-cadre">
          <table class="qa-table qa-executions">
            <thead><tr><th scope="col">Début</th><th scope="col">Cible</th><th scope="col">Résultat</th><th scope="col">Détail</th><th scope="col"><span class="plbls-sr-only">Actions</span></th></tr></thead>
            <tbody>
              {#each executions as e (e.id)}
                {@const r = resultatSauvegarde(e.result)}
                {@const echecs = echecsExecution(e)}
                <tr>
                  <td class="v-mono qa-nowrap">{dateHeure(e.started_at)}</td>
                  <td>{e.target}<div class="qa-petit">{e.trigger === 'scheduled' ? 'planifié' : (e.author?.name || e.author?.sub || 'manuel')}</div></td>
                  <td><span class="v-tag {r.tone}">{r.label}</span></td>
                  <td>
                    <div class="qa-petit">{detailExecution(e)}</div>
                    {#each echecs as m (m)}<div class="qa-petit qa-rouge">{m}</div>{/each}
                  </td>
                  <td class="qa-droite"><button class="plbls-button plbls-button--compact plbls-button--discret" onclick={() => void ouvrirExecution(e.id)}>Détail</button></td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if suiteExecutions}<button class="plbls-button plbls-button--compact plbls-button--discret" onclick={() => void plusExecutions()}>Plus ancien</button>{/if}
      {/if}
    </section>

    <section aria-labelledby="qa-titre-restaurations" class="qa-bloc">
      <h3 id="qa-titre-restaurations" class="v-titre qa-moyen">Restaurations</h3>
      {#if !restaurations.length}
        <p class="v-note">Aucune restauration.</p>
      {:else}
        <div class="qa-table-cadre">
          <table class="qa-table qa-executions">
            <thead><tr><th scope="col">Début</th><th scope="col">Élément</th><th scope="col">Vers</th><th scope="col">Résultat</th></tr></thead>
            <tbody>
              {#each restaurations as x (x.id)}
                {@const r = resultatSauvegarde(x.result)}
                <tr>
                  <td class="v-mono qa-nowrap">{dateHeure(x.started_at)}<div class="qa-petit">{x.author.name || x.author.sub}</div></td>
                  <td>{x.element}<div class="qa-petit">{nomGenreElement(x.kind)} · {x.target} · <span class="v-mono">{x.snapshot}</span></div></td>
                  <td>
                    <div class="v-mono qa-casse">{x.destination}</div>
                    <div class="qa-petit">{x.mode === 'original' ? 'à la place de l’original' : 'copie'}</div>
                    {#if x.kind === 'etat' && x.result === 'succeeded'}<div class="qa-petit">Bascule à la main, Quai arrêté (procédure dans la documentation de Quai).</div>{/if}
                  </td>
                  <td><span class="v-tag {r.tone}">{r.label}</span><div class="qa-petit">{x.result === 'running' ? 'en cours' : duree(x.started_at, x.finished_at)}</div>{#if x.message}<div class="qa-petit {x.result === 'failed' ? 'qa-rouge' : ''}">{x.message}</div>{/if}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if suiteRestaurations}<button class="plbls-button plbls-button--compact plbls-button--discret" onclick={() => void plusRestaurations()}>Plus ancien</button>{/if}
      {/if}
    </section>
  {/if}
</div>

{#if choixLancement}
  <Modal title="Lancer un backup" onclose={() => (choixLancement = false)}>
    <div class="qa-modale">
      <p class="v-note">Une seule opération de backup à la fois pour tout Quai.</p>
      {#each cibles as c (c.id)}
        <div class="qa-ligne-modale">
          <div class="grow"><strong>{c.name}</strong><div class="qa-petit">{contenuCible(c)}</div></div>
          <button class="plbls-button plbls-button--compact" disabled={!!busy} onclick={() => void lancer(c)}>Lancer</button>
        </div>
      {/each}
    </div>
  </Modal>
{/if}

{#if vueInstantane}
  {@const s = vueInstantane}
  {@const i = integrite(s)}
  <Modal title="Instantané {s.id}" wide onclose={() => (vueInstantane = null)}>
    <div class="qa-modale">
      <p class="v-note">{s.target} · {dateHeure(s.date)} · {taille(s.total_size)} ({taille(s.uploaded_size)} nouvellement envoyés)</p>
      <p class="v-note {i.tone === 'dgr' ? 'qa-rouge' : ''}">{i.label}</p>
      <div class="qa-table-cadre">
        <table class="qa-table">
          <thead><tr><th scope="col">Élément</th><th scope="col">Genre</th><th scope="col">Taille</th></tr></thead>
          <tbody>
            {#each s.elements as el (el.name)}<tr><td class="v-mono">{el.name}</td><td>{nomGenreElement(el.kind)}</td><td>{taille(el.size)}</td></tr>{/each}
          </tbody>
        </table>
      </div>
      <div class="qa-modale-actions">
        {#if droits.piloter}<button class="plbls-button plbls-button--contour" disabled={!!busy || actif} onclick={() => void verifier(s)}>Vérifier</button>{/if}
        {#if droits.administrer}<button class="plbls-button plbls-button--contour" disabled={actif} onclick={() => { aRestaurer = s; vueInstantane = null }}>Restaurer…</button>{/if}
      </div>
    </div>
  </Modal>
{/if}

{#if vueExecution}
  {@const e = vueExecution}
  {@const r = resultatSauvegarde(e.result)}
  <Modal title="Exécution {e.id} · {e.target}" wide onclose={() => (vueExecution = null)}>
    <div class="qa-modale">
      <p class="v-note"><span class="v-tag {r.tone}">{r.label}</span> {detailExecution(e)}</p>
      {#if e.message}<p class="v-note {e.result === 'failed' ? 'qa-rouge' : ''}">{e.message}</p>{/if}
      <p class="v-note">
        {e.snapshot ? `Instantané ${e.snapshot}` : 'Aucun instantané écrit'}{e.pruned_snapshots !== null ? ` · ${e.pruned_snapshots} supprimé${e.pruned_snapshots > 1 ? 's' : ''} par la rétention` : ''}{e.freed_size !== null ? ` · ${taille(e.freed_size)} libérés` : ''}
      </p>
      {#if e.elements.length}
        <div class="qa-table-cadre">
          <table class="qa-table qa-elements">
            <thead><tr><th scope="col">Élément</th><th scope="col">Résultat</th><th scope="col">Taille</th><th scope="col">Envoyés</th><th scope="col">Blocs</th><th scope="col">Durée</th></tr></thead>
            <tbody>
              {#each e.elements as el (el.name)}
                {@const re = resultatSauvegarde(el.result)}
                <tr>
                  <td class="v-mono">{el.name}<div class="qa-petit">{nomGenreElement(el.kind)}</div>{#if el.message}<div class="qa-petit {el.result === 'failed' ? 'qa-rouge' : ''}">{el.message}</div>{/if}</td>
                  <td><span class="v-tag {re.tone}">{re.label}</span></td>
                  <td>{taille(el.size)}</td>
                  <td>{taille(el.uploaded_size)}</td>
                  <td class="qa-petit">{el.new_chunks !== null ? `${el.new_chunks} nouveaux, ${el.reused_chunks ?? 0} réutilisés` : '—'}</td>
                  <td class="qa-nowrap">{(el.duration_ms / 1000).toLocaleString('fr-FR', { maximumFractionDigits: 1 })} s</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {:else}
        <p class="v-note">{e.result === 'running' ? 'Les éléments apparaissent au fil de l’exécution.' : 'Aucun élément.'}</p>
      {/if}
    </div>
  </Modal>
{/if}

{#if aRestaurer}
  <QuaiRestauration instantane={aRestaurer} onclose={() => (aRestaurer = null)} onlance={restaurationLancee} />
{/if}

<style>
  .qa-retour { font-size: 14px; color: var(--rose-texte); text-decoration: none; }
  .qa-retour:hover { text-decoration: underline; }
  .qa-tete { display: flex; flex-wrap: wrap; gap: var(--espace-4); align-items: flex-end; justify-content: space-between; }
  .qa-tete-texte { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  .qa-grand { font-size: clamp(28px, 5vw, 40px); }
  .qa-sous { margin: 0; color: var(--encre-2); font-size: 15px; overflow-wrap: anywhere; }
  .qa-actions { display: flex; flex-wrap: wrap; gap: 10px; }
  .qa-bandeau { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: center; padding: 14px 18px; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); font-size: 14px; }
  .qa-bandeau--att { background: var(--attention-fond); color: var(--attention); box-shadow: none; }
  .qa-bandeau a { color: inherit; font-weight: 600; }
  .qa-pulse { animation: qa-pulse 1.6s ease-in-out infinite; }
  @keyframes qa-pulse { 50% { opacity: 0.35; } }
  @media (prefers-reduced-motion: reduce) { .qa-pulse { animation: none; } }
  .qa-bloc { display: flex; flex-direction: column; gap: 14px; }
  .qa-bloc-tete { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: center; justify-content: space-between; }
  .qa-filtre { display: flex; gap: var(--espace-2); align-items: center; font-size: 14px; color: var(--encre-2); }
  .qa-cibles { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(280px, 100%), 1fr)); gap: var(--espace-4); }
  .qa-cible { display: flex; flex-direction: column; gap: var(--espace-2); min-width: 0; }
  .qa-cible-tete { display: flex; gap: var(--espace-2); align-items: center; justify-content: space-between; }
  .qa-cible-tete h4 { margin: 0; overflow-wrap: anywhere; }
  .qa-cible-texte { margin: 0; font-size: 14px; color: var(--encre-2); overflow-wrap: anywhere; }
  .qa-cible-def { display: grid; grid-template-columns: max-content 1fr; gap: 4px 14px; margin: 4px 0 0; font-size: 13px; }
  .qa-cible-def dt { color: var(--gris); }
  .qa-cible-def dd { margin: 0; }
  .qa-cible-pied { display: flex; flex-wrap: wrap; gap: var(--espace-2); justify-content: flex-end; margin-top: auto; padding-top: var(--espace-2); }
  .qa-instantanes, .qa-executions { min-width: 720px; }
  .qa-elements { min-width: 640px; }
  .qa-nowrap { white-space: nowrap; }
  .qa-casse { overflow-wrap: anywhere; }
  .qa-droite { text-align: right; }
  .qa-boutons { display: inline-flex; flex-wrap: wrap; gap: 6px; justify-content: flex-end; }
  .qa-modale { display: flex; flex-direction: column; gap: var(--espace-3); }
  .qa-modale p { margin: 0; }
  .qa-ligne-modale { display: flex; gap: var(--espace-3); align-items: center; padding-top: 10px; border-top: 1px solid var(--trait); }
  .qa-modale-actions { display: flex; flex-wrap: wrap; gap: var(--espace-2); justify-content: flex-end; }
</style>
