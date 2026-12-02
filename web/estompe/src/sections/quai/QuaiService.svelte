<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import Loader from '../../components/Loader.svelte'
  import { confirmer } from '../../lib/confirm.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { notify } from '../../lib/ui'
  import QuaiDeploiement from './QuaiDeploiement.svelte'
  import { dateHeure, detailHistorique, digestCourt, enPlace, nomStrategie, peutRevenir, quaiApi, raisonRepliTags, resultatInfo, type Deploiement, type DroitsQuai, type Reconciliation, type ResumePortee, type Route, type Service, type TagImage } from './quai'

  let { nom, droits }: { nom: string; droits: DroitsQuai } = $props()

  type Onglet = 'deploiements' | 'configuration' | 'domaines' | 'volumes'
  const ONGLETS: { id: Onglet; label: string }[] = [{ id: 'deploiements', label: 'Déploiements' }, { id: 'configuration', label: 'Configuration' }, { id: 'domaines', label: 'Domaines' }, { id: 'volumes', label: 'Volumes' }]

  let service = $state.raw<Service | null>(null)
  let failed = $state(false)
  let routes = $state.raw<Route[]>([])
  let portee = $state.raw<ResumePortee | null>(null)
  let recon = $state.raw<Reconciliation | null>(null)
  let historique = $state.raw<Deploiement[]>([])
  let suite = $state<number | null>(null)
  let choisi = $state<number | null>(null)
  let onglet = $state<Onglet>('deploiements')
  let tag = $state('')
  let busy = $state('')
  let tags = $state.raw<TagImage[] | null>(null)
  let repli = $state('')
  let saisieLibre = $state(false)
  let tagListe = $state('')

  const enCours = $derived(historique.find((d) => d.result === 'running'))
  const affiche = $derived(historique.find((d) => d.id === choisi) ?? enCours ?? historique[0])
  const place = $derived(enPlace(historique))
  const tagsConnus = $derived([...new Set([service?.tag, ...(tags ?? []).map((t) => t.tag), ...historique.map((d) => d.tag)].filter((t): t is string => !!t))])
  const modeListe = $derived(!saisieLibre && !repli && !!tags?.length)
  const tagChoisi = $derived(modeListe ? tags?.find((t) => t.tag === tagListe) : undefined)
  const ecarts = $derived((recon?.drifts ?? []).filter((e) => e.service === nom))
  const actifs = $derived(service?.containers?.filter((c) => c.state === 'running').length ?? 0)

  async function chargerHistorique() {
    try {
      const p = await quaiApi.deploiements(nom)
      historique = p.deployments
      suite = p.next
    } catch (e) { notify.error(e, 'L’historique des déploiements est indisponible') }
  }

  async function load() {
    try {
      service = await quaiApi.service(nom)
      failed = false
      if (!tag) tag = service.tag
    } catch (e) { failed = true; notify.error(e, 'Le service n’a pas pu être lu') }
    quaiApi.routes().then((r) => (routes = r.routes.filter((x) => x.service === nom)), () => {})
    quaiApi.coffre().then((c) => (portee = c.scopes.find((s) => s.scope === nom) ?? null), () => {})
    quaiApi.reconciliation().then((r) => (recon = r), () => {})
  }

  async function chargerTags() {
    try {
      const r = await quaiApi.tags(nom)
      tags = r.tags
      repli = r.tags.length ? '' : 'Aucun tag publié pour cette image : saisir le tag.'
      if (tagListe && !r.tags.some((t) => t.tag === tagListe)) tagListe = ''
    } catch (e) { tags = []; repli = raisonRepliTags(e) }
  }

  $effect(() => { void load(); void chargerHistorique() })
  $effect(() => { if (droits.piloter) void chargerTags() })

  async function plus() {
    if (!suite) return
    try {
      const p = await quaiApi.deploiements(nom, suite)
      historique = [...historique, ...p.deployments]
      suite = p.next
    } catch (e) { notify.error(e, 'La suite de l’historique est indisponible') }
  }

  async function action(quoi: 'demarrer' | 'redemarrer' | 'arreter') {
    if (quoi === 'arreter' && !(await confirmer({ titre: `Arrêter ${nom} ?`, message: 'Chaque conteneur du service reçoit SIGTERM, puis SIGKILL après le délai d’arrêt. Le service reste arrêté jusqu’au prochain démarrage.', action: 'Arrêter', destructif: true }))) return
    busy = quoi
    try {
      service = await quaiApi[quoi](nom)
      notify.ok(quoi === 'arreter' ? 'Service arrêté.' : quoi === 'demarrer' ? 'Service démarré.' : 'Service redémarré.')
      void load()
    } catch (e) { notify.error(e, 'L’action n’a pas abouti') } finally { busy = '' }
  }

  async function deployer() {
    const choix = tagChoisi
    const t = modeListe ? (choix?.tag ?? '') : tag.trim()
    if (!t) return
    busy = 'deployer'
    try {
      const { deployment } = await quaiApi.deployer(nom, t, choix?.digest)
      historique = [deployment, ...historique]
      choisi = deployment.id
      onglet = 'deploiements'
    } catch (e) { notify.error(e, 'Le déploiement n’a pas pu être lancé') } finally { busy = '' }
  }

  async function revenir(d: Deploiement) {
    const ok = await confirmer({ titre: `Revenir à ${d.tag} ?`, message: `Un nouveau déploiement relance cette version (image épinglée${d.digest ? ` ${d.digest.slice(0, 19)}…` : ''}) avec la stratégie actuelle du service. Les migrations de base faites depuis ne sont pas défaites.`, action: 'Revenir à cette version', destructif: true })
    if (!ok) return
    busy = `r${d.id}`
    try {
      const { deployment } = await quaiApi.revenir(nom, d.id)
      historique = [deployment, ...historique]
      choisi = deployment.id
    } catch (e) { notify.error(e, 'Le retour arrière n’a pas pu être lancé') } finally { busy = '' }
  }

  function fini(d: Deploiement) {
    historique = historique.map((h) => (h.id === d.id ? d : h))
    void load()
    if (droits.piloter) void chargerTags()
  }
</script>

<div class="film-page qa-page">
  <a class="qa-retour" href={hrefs.quai()}>← Services</a>
  {#if !service}
    {#if failed}
      <div class="v-empty"><Icon name="alerte" size={28} /><p class="v-note">Le service « {nom} » n’a pas pu être lu.</p></div>
    {:else}
      <Loader />
    {/if}
  {:else}
    <header class="qa-tete">
      <div class="qa-tete-texte">
        <h2 class="v-titre qa-grand">{service.name}</h2>
        <div class="qa-puces">
          <span class="qa-puce v-mono">{service.image}:{service.tag}</span>
          <span class="qa-puce">{nomStrategie(service.strategy)}{service.strategy === 'bleu-vert' ? ` · drainage ${service.drain_timeout_s ?? 30} s` : ''}</span>
          {#each routes as r (r.id)}<span class="qa-puce">{r.domain}{r.path_prefix}</span>{/each}
          <span class="qa-puce">{service.desired_state === 'running' ? `${actifs} ${actifs > 1 ? 'conteneurs actifs' : 'conteneur actif'}` : 'arrêt voulu'}</span>
        </div>
      </div>
      {#if droits.piloter}
        <div class="qa-actions">
          {#if service.desired_state === 'stopped' || !actifs}
            <button class="plbls-button plbls-button--contour" disabled={!!busy} onclick={() => void action('demarrer')}>Démarrer</button>
          {:else}
            <button class="plbls-button plbls-button--contour" disabled={!!busy} onclick={() => void action('redemarrer')}>Redémarrer</button>
            <button class="plbls-button plbls-button--contour plbls-button--danger" disabled={!!busy} onclick={() => void action('arreter')}>Arrêter</button>
          {/if}
        </div>
      {/if}
    </header>

    {#each ecarts as e, i (i)}
      <div class="plbls-alert" role="status"><p class="plbls-alert__corps">{e.message}</p></div>
    {/each}

    <nav class="qa-onglets" aria-label="Onglets du service">
      {#each ONGLETS as o (o.id)}
        <button class="qa-onglet" aria-current={onglet === o.id ? 'page' : undefined} onclick={() => (onglet = o.id)}>{o.label}</button>
      {/each}
      <a class="qa-onglet" href={hrefs.quai('coffre', nom)}>Variables et secrets{portee ? ` (${portee.variables + portee.inherited})` : ''}</a>
    </nav>

    {#if onglet === 'deploiements'}
      <div class="qa-colonnes">
        <div class="qa-principal">
          {#if affiche}
            {#key affiche.id}
              <QuaiDeploiement deploiement={affiche} {historique} drainage={service.drain_timeout_s} {droits} onfin={fini} />
            {/key}
          {:else}
            <div class="qa-carte"><p class="v-note">Aucun déploiement pour ce service.</p></div>
          {/if}
        </div>
        <aside class="qa-cote" aria-labelledby="qa-titre-historique">
          {#if droits.piloter}
            <form class="qa-carte qa-pile" onsubmit={(e) => { e.preventDefault(); void deployer() }}>
              <h2 class="v-titre qa-petit-titre">Déployer une version</h2>
              {#if tags === null}
                <p class="v-note">Lecture des tags…</p>
              {:else if modeListe}
                <fieldset class="qa-tags">
                  <legend class="plbls-field__label">Tags de {service.image}</legend>
                  <div class="qa-tags-liste">
                    {#each tags as t (t.tag)}
                      <label class="qa-tag" class:qa-tag--choisi={tagListe === t.tag}>
                        <input type="radio" name="qa-tag" value={t.tag} bind:group={tagListe} />
                        <span class="qa-tag-corps">
                          <span class="qa-tag-nom"><span class="v-mono">{t.tag}</span>{#if t.deployed}<span class="v-tag ok">en place</span>{/if}</span>
                          <span class="qa-petit">{dateHeure(t.created_at)} · <span class="v-mono" title={t.digest}>{digestCourt(t.digest)}</span></span>
                        </span>
                      </label>
                    {/each}
                  </div>
                </fieldset>
                <button type="button" class="plbls-button plbls-button--lien qa-bascule" onclick={() => (saisieLibre = true)}>Saisir un tag</button>
              {:else}
                {#if repli}<p class="v-note">{repli}</p>{/if}
                <label class="plbls-field qa-champ"><span class="plbls-field__label">Tag de {service.image}</span>
                  <input class="plbls-input v-mono" list="qa-tags" bind:value={tag} required autocomplete="off" />
                </label>
                <datalist id="qa-tags">{#each tagsConnus as t (t)}<option value={t}></option>{/each}</datalist>
                {#if saisieLibre}<button type="button" class="plbls-button plbls-button--lien qa-bascule" onclick={() => (saisieLibre = false)}>Choisir dans la liste</button>{/if}
              {/if}
              <button type="submit" class="plbls-button" disabled={!!busy || !!enCours || tags === null || (modeListe ? !tagChoisi : !tag.trim())}>Déployer{tagChoisi ? ` ${tagChoisi.tag}` : ''}</button>
              {#if enCours}<p class="v-note">Un déploiement est en cours.</p>{/if}
            </form>
          {/if}
          <div class="qa-carte qa-pile">
            <h2 id="qa-titre-historique" class="v-titre qa-petit-titre">Historique</h2>
            {#each historique as h (h.id)}
              {@const r = resultatInfo(h.result)}
              <div class="qa-histo" class:qa-histo--choisi={affiche?.id === h.id}>
                <span class="qa-pastille qa-pastille--{r.tone}" aria-hidden="true"></span>
                <button class="qa-histo-corps" onclick={() => (choisi = h.id)} aria-pressed={affiche?.id === h.id}>
                  <span class="v-mono">{h.tag}{h.id === place ? ' · en place' : ''}</span>
                  <span class="qa-petit">{detailHistorique(h)}</span>
                </button>
                {#if droits.piloter && peutRevenir(h, place)}
                  <button class="plbls-button plbls-button--compact plbls-button--contour" disabled={!!busy || !!enCours} onclick={() => void revenir(h)}>Revenir</button>
                {/if}
              </div>
            {:else}
              <p class="v-note">Aucun déploiement.</p>
            {/each}
            {#if suite}<button class="plbls-button plbls-button--compact plbls-button--discret" onclick={() => void plus()}>Plus ancien</button>{/if}
          </div>
        </aside>
      </div>
    {:else if onglet === 'configuration'}
      <div class="qa-carte">
        <dl class="qa-def">
          <dt>Image</dt><dd class="v-mono">{service.image}:{service.tag}</dd>
          <dt>Stratégie</dt><dd>{nomStrategie(service.strategy)}</dd>
          <dt>État voulu</dt><dd>{service.desired_state === 'running' ? 'démarré' : 'arrêté'}</dd>
          <dt>Redémarrage</dt><dd class="v-mono">{service.restart ?? 'unless-stopped'}</dd>
          <dt>Délai d’arrêt</dt><dd>{service.stop_timeout_s ?? 10} s</dd>
          {#if service.strategy === 'bleu-vert'}<dt>Drainage</dt><dd>{service.drain_timeout_s ?? 30} s</dd>{/if}
          {#if service.command?.length}<dt>Commande</dt><dd class="v-mono">{service.command.join(' ')}</dd>{/if}
          <dt>Healthcheck</dt><dd class="v-mono">{service.healthcheck ? `${service.healthcheck.test.join(' ')} · toutes les ${service.healthcheck.interval_s ?? 10} s` : 'aucun'}</dd>
          <dt>Réseaux</dt><dd class="v-mono">{service.networks?.join(', ') || 'aucun'}</dd>
          <dt>Ports</dt><dd class="v-mono">{service.ports?.map((p) => `${p.ip ?? '127.0.0.1'}:${p.host} → ${p.container}/${p.protocol ?? 'tcp'}`).join(', ') || 'aucun'}</dd>
          {#each Object.entries(service.env ?? {}) as [k, v] (k)}<dt class="v-mono">{k}</dt><dd class="v-mono">{v}</dd>{/each}
        </dl>
      </div>
      <h3 class="v-titre qa-petit-titre">Conteneurs</h3>
      {#if service.containers === null}
        <p class="v-note">Docker est injoignable.</p>
      {:else if !service.containers.length}
        <p class="v-note">Aucun conteneur.</p>
      {:else}
        <div class="qa-table-cadre">
          <table class="qa-table">
            <thead><tr><th scope="col">Nom</th><th scope="col">État</th><th scope="col">Santé</th><th scope="col">À jour</th></tr></thead>
            <tbody>
              {#each service.containers as c (c.id)}
                <tr><td class="v-mono">{c.name}</td><td>{c.state}</td><td>{c.health ?? '—'}</td><td><span class="v-tag {c.up_to_date ? 'ok' : 'att'}">{c.up_to_date ? 'Oui' : 'Pas à jour'}</span></td></tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    {:else if onglet === 'domaines'}
      {#if !routes.length}
        <p class="v-note">Aucune route du proxy public : le service est interne.</p>
      {:else}
        <div class="qa-table-cadre">
          <table class="qa-table">
            <thead><tr><th scope="col">Domaine</th><th scope="col">Port</th><th scope="col">Cible</th><th scope="col">Websockets</th></tr></thead>
            <tbody>
              {#each routes as r (r.id)}
                <tr><td class="v-mono">{r.domain}{r.path_prefix}</td><td class="v-mono">{r.port}</td><td class="v-mono">{r.target ?? 'aucune'}</td><td>{r.websockets === false ? 'non' : 'oui'}</td></tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    {:else if onglet === 'volumes'}
      {#if !service.volumes?.length}
        <p class="v-note">Aucun volume.</p>
      {:else}
        <div class="qa-table-cadre">
          <table class="qa-table">
            <thead><tr><th scope="col">Source</th><th scope="col">Point de montage</th><th scope="col">Accès</th></tr></thead>
            <tbody>
              {#each service.volumes as v (v.target)}
                <tr><td class="v-mono">{v.source}</td><td class="v-mono">{v.target}</td><td>{v.read_only ? 'lecture seule' : 'lecture et écriture'}</td></tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    {/if}
  {/if}
</div>

<style>
  .qa-retour { font-size: 14px; color: var(--rose-texte); text-decoration: none; }
  .qa-retour:hover { text-decoration: underline; }
  .qa-tete { display: flex; flex-wrap: wrap; gap: var(--espace-4); align-items: flex-end; justify-content: space-between; }
  .qa-tete-texte { display: flex; flex-direction: column; gap: var(--espace-2); min-width: 0; }
  .qa-grand { font-size: clamp(28px, 5vw, 40px); overflow-wrap: anywhere; }
  .qa-puces { display: flex; flex-wrap: wrap; gap: var(--espace-2); font-size: 13px; }
  .qa-puce { padding: 4px 10px; border-radius: var(--r-p); background: var(--papier-2); color: var(--encre-2); overflow-wrap: anywhere; }
  .qa-actions { display: flex; flex-wrap: wrap; gap: 10px; }
  .qa-onglets { display: flex; flex-wrap: wrap; gap: 4px; border-bottom: 1px solid var(--trait); }
  .qa-onglet { padding: 12px 16px; border: 0; border-bottom: 2px solid transparent; background: none; color: var(--gris); font: inherit; font-size: 14px; text-decoration: none; cursor: pointer; }
  .qa-onglet:hover { color: var(--encre); }
  .qa-onglet[aria-current='page'] { color: var(--encre); font-weight: 600; border-bottom-color: var(--encre); }
  .qa-onglet:focus-visible { outline: none; box-shadow: var(--anneau-in); }
  .qa-colonnes { display: flex; flex-wrap: wrap; gap: var(--espace-6); align-items: flex-start; }
  .qa-principal { flex: 999 1 520px; min-width: 0; }
  .qa-cote { flex: 1 1 300px; min-width: 0; display: flex; flex-direction: column; gap: 14px; }
  :global(.qa-carte) { padding: 22px; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); }
  .qa-pile { display: flex; flex-direction: column; gap: var(--espace-3); }
  :global(.qa-petit-titre) { font-size: 18px; }
  .qa-champ { max-width: none; }
  .qa-champ input { width: 100%; box-sizing: border-box; }
  .qa-tags { display: flex; flex-direction: column; gap: var(--espace-2); min-width: 0; margin: 0; padding: 0; border: 0; }
  .qa-tags-liste { display: flex; flex-direction: column; gap: 4px; max-height: 320px; overflow-y: auto; }
  .qa-tag { display: flex; gap: var(--espace-2); align-items: flex-start; padding: 8px 10px; border-radius: var(--r-xs); cursor: pointer; }
  .qa-tag:hover { background: var(--papier-2); }
  .qa-tag--choisi { background: var(--rose-doux); }
  .qa-tag input { margin-top: 3px; }
  .qa-tag-corps { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .qa-tag-nom { display: flex; flex-wrap: wrap; gap: var(--espace-2); align-items: center; overflow-wrap: anywhere; }
  .qa-bascule { align-self: flex-start; }
  .qa-histo { display: flex; gap: var(--espace-3); align-items: center; padding-top: 10px; border-top: 1px solid var(--trait); }
  .qa-histo-corps { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; padding: 2px 4px; border: 0; border-radius: var(--r-xs); background: none; color: var(--encre); font: inherit; text-align: left; cursor: pointer; }
  .qa-histo-corps:hover { background: var(--papier-2); }
  .qa-histo-corps:focus-visible { outline: none; box-shadow: var(--anneau); }
  .qa-histo--choisi .qa-histo-corps { background: var(--rose-doux); }
  .qa-def { display: grid; grid-template-columns: minmax(120px, max-content) 1fr; gap: 8px 20px; margin: 0; font-size: 14px; }
  .qa-def dt { color: var(--gris); }
  .qa-def dd { margin: 0; overflow-wrap: anywhere; }
</style>
