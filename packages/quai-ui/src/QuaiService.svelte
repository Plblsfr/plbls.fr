<script lang="ts">
  import Icon from './Icon.svelte'
  import Loader from './Loader.svelte'
  import { confirmer, estErreurApi, hrefs, messageOf, notify } from './hote'
  import QuaiDeploiement from './QuaiDeploiement.svelte'
  import QuaiLogs from './QuaiLogs.svelte'
  import QuaiMetriques from './QuaiMetriques.svelte'
  import { disponibilite, sondeDuDomaine, surveillanceApi, type Sonde } from './surveillance'
  import { adoptes, dateHeure, detailHistorique, digestCourt, dnsRoute, enPlace, lignesPlan, messageResultatDns, nomStrategie, origineEnMarche, peutRevenir, quaiApi, raisonRepliTags, remplacementsNonGeres, resultatDnsDeRoute, resultatInfo, resumePlan, type Deploiement, type DroitsQuai, type InfoDns, type PlanDns, type Reconciliation, type ResultatDns, type ResumePortee, type Route, type Service, type TagImage } from './quai'

  let { nom, droits }: { nom: string; droits: DroitsQuai } = $props()

  type Onglet = 'deploiements' | 'logs' | 'metriques' | 'configuration' | 'domaines' | 'volumes'
  const ONGLETS: { id: Onglet; label: string }[] = [{ id: 'deploiements', label: 'Déploiements' }, { id: 'logs', label: 'Logs' }, { id: 'metriques', label: 'Métriques' }, { id: 'configuration', label: 'Configuration' }, { id: 'domaines', label: 'Domaines' }, { id: 'volumes', label: 'Volumes' }]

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
  let volumesAdoptes = $state.raw<Set<string> | null>(null)
  let reseauxAdoptes = $state.raw<Set<string> | null>(null)
  let tags = $state.raw<TagImage[] | null>(null)
  let repli = $state('')
  let saisieLibre = $state(false)
  let tagListe = $state('')
  let dns = $state.raw<InfoDns | null>(null)
  let sondes = $state.raw<Sonde[] | null>(null)
  let ajout = $state({ domaine: '', prefixe: '', port: null as number | null, avecDns: false, proxied: false })
  let plan = $state.raw<PlanDns | null>(null)
  let planCle = $state('')
  let planErreur = $state('')
  let edition = $state<{ route: Route; proxied: boolean; plan: PlanDns | null; erreur: string } | null>(null)

  const enCours = $derived(historique.find((d) => d.result === 'running'))
  const affiche = $derived(historique.find((d) => d.id === choisi) ?? enCours ?? historique[0])
  const place = $derived(enPlace(historique))
  const tagsConnus = $derived([...new Set([service?.tag, ...(tags ?? []).map((t) => t.tag), ...historique.map((d) => d.tag)].filter((t): t is string => !!t))])
  const modeListe = $derived(!saisieLibre && !repli && !!tags?.length)
  const tagChoisi = $derived(modeListe ? tags?.find((t) => t.tag === tagListe) : undefined)
  const ecarts = $derived((recon?.drifts ?? []).filter((e) => e.service === nom && e.kind !== 'legacy_running'))
  const actifs = $derived(service?.containers?.filter((c) => c.state === 'running').length ?? 0)
  const origines = $derived(service?.legacy_containers ?? [])
  const origineActive = $derived(!!service && origineEnMarche(service))
  const domaineSaisi = $derived(ajout.domaine.trim().toLowerCase())
  const avecDns = $derived(ajout.avecDns && !!dns?.configured)
  const cleAjout = $derived(`${domaineSaisi}|${ajout.proxied}`)
  const planAJour = $derived(!!domaineSaisi && planCle === cleAjout)
  const portSaisi = $derived(ajout.port ?? 0)
  const nomsConteneurs = $derived([...new Set([...(service?.containers ?? []), ...origines].map((c) => c.name))])
  const ajoutValide = $derived(!!domaineSaisi && Number.isInteger(portSaisi) && portSaisi > 0 && portSaisi < 65536)

  $effect(() => {
    if (onglet === 'volumes' && !volumesAdoptes) quaiApi.volumes().then((r) => (volumesAdoptes = adoptes(r.volumes)), () => (volumesAdoptes = new Set()))
    if (onglet === 'domaines' && !sondes) surveillanceApi.sondes().then((r) => (sondes = r.probes), () => (sondes = []))
    if (onglet === 'configuration' && !reseauxAdoptes) quaiApi.reseaux().then((r) => (reseauxAdoptes = adoptes(r.networks)), () => (reseauxAdoptes = new Set()))
  })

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
    void chargerRoutes()
    if (droits.administrer) quaiApi.dns().then((d) => { if (!dns) ajout.avecDns = d.configured; dns = d }, () => {})
    quaiApi.coffre().then((c) => (portee = c.scopes.find((s) => s.scope === nom) ?? null), () => {})
    quaiApi.reconciliation().then((r) => (recon = r), () => {})
  }

  async function chargerRoutes() {
    const r = await quaiApi.routes().catch(() => null)
    if (!r) return
    routes = r.routes.filter((x) => x.service === nom)
    if (!ajout.port) ajout.port = routes[0]?.port ?? service?.ports?.[0]?.container ?? null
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

  function annoncer(r: ResultatDns) {
    const m = messageResultatDns(r)
    if (m.tone === 'ok') notify.ok(m.texte)
    else if (m.tone === 'dgr') notify.fail(m.texte)
    else notify.info(m.texte)
    for (const w of r.warnings) notify.info(w.message)
  }

  async function confirmerRemplacement(p: PlanDns | null, domaine: string) {
    const lignes = p ? remplacementsNonGeres(p) : []
    return confirmer({ titre: `Remplacer le DNS de ${domaine} ?`, message: `Des enregistrements existants ne sont pas gérés par Quai. Ils seront remplacés et Quai les gérera ensuite. ${lignes.length ? `Avant → après : ${lignes.join(' ; ')}.` : 'Le détail est dans la vue DNS.'}`, action: 'Remplacer', destructif: true })
  }

  async function appliquerDns(domaine: string, proxied: boolean, confirm: boolean): Promise<boolean> {
    try {
      const a = await quaiApi.dnsAppliquer(domaine, { proxied, confirm })
      annoncer({ result: a.result, message: null, warnings: a.warnings })
      return true
    } catch (e) {
      if (!confirm && estErreurApi(e) && e.code === 'dns_record_unmanaged') {
        const p = await quaiApi.dnsPlan(domaine, proxied).catch(() => null)
        return (await confirmerRemplacement(p, domaine)) && appliquerDns(domaine, proxied, true)
      }
      notify.error(e, 'L’enregistrement DNS n’a pas pu être appliqué')
      return false
    }
  }

  async function apercevoir() {
    const cle = cleAjout
    planErreur = ''
    busy = 'plan'
    try {
      const p = await quaiApi.dnsPlan(domaineSaisi, ajout.proxied)
      if (cle === cleAjout) plan = p
    } catch (e) { plan = null; planErreur = messageOf(e, 'L’aperçu DNS est indisponible.') } finally { busy = '' }
    if (cle === cleAjout) planCle = cle
  }

  async function ajouterRoute() {
    if (!ajoutValide) return
    if (avecDns && !planAJour) return void apercevoir()
    const domaine = domaineSaisi
    const { proxied } = ajout
    const prefixe = ajout.prefixe.trim()
    busy = 'route'
    try {
      const r = await quaiApi.creerRoute({ domain: domaine, ...(prefixe ? { path_prefix: prefixe } : {}), service: nom, port: portSaisi, ...(avecDns ? { dns: { proxied, confirm: false } } : {}) })
      notify.ok(`Route ${domaine}${r.path_prefix ?? ''} ajoutée.`)
      const res = resultatDnsDeRoute(r)
      const p = plan
      ajout = { ...ajout, domaine: '', prefixe: '' }
      plan = null
      planCle = ''
      if (res?.result === 'needs_confirm') {
        if (await confirmerRemplacement(p ?? (await quaiApi.dnsPlan(domaine, proxied).catch(() => null)), domaine)) await appliquerDns(domaine, proxied, true)
      } else if (res) annoncer(res)
      await chargerRoutes()
    } catch (e) { notify.error(e, 'La route n’a pas pu être ajoutée') } finally { busy = '' }
  }

  async function planEdition() {
    const e = edition
    if (!e) return
    e.plan = null
    e.erreur = ''
    const proxied = e.proxied
    try {
      const p = await quaiApi.dnsPlan(e.route.domain, proxied)
      if (edition === e && e.proxied === proxied) e.plan = p
    } catch (err) { if (edition === e) e.erreur = messageOf(err, 'L’aperçu DNS est indisponible.') }
  }

  function ouvrirDns(r: Route) {
    edition = edition?.route.id === r.id ? null : { route: r, proxied: r.dns?.proxied ?? false, plan: null, erreur: '' }
    void planEdition()
  }

  async function validerEdition() {
    const e = edition
    if (!e?.plan) return
    busy = 'dns'
    const domaine = e.route.domain
    const ok = e.plan.needs_confirm ? (await confirmerRemplacement(e.plan, domaine)) && (await appliquerDns(domaine, e.proxied, true)) : await appliquerDns(domaine, e.proxied, false)
    busy = ''
    if (!ok) return
    if (edition === e) edition = null
    await chargerRoutes()
  }

  async function retirerDns(r: Route) {
    if (!(await confirmer({ titre: `Retirer le DNS de ${r.domain} ?`, message: 'Les enregistrements créés par Quai pour ce domaine sont supprimés chez Cloudflare ; les autres ne sont pas touchés. Le domaine ne mènera plus au VPS.', action: 'Retirer', destructif: true }))) return
    busy = `dns${r.id}`
    try {
      await quaiApi.dnsRetirer(r.domain)
      notify.ok('Enregistrement DNS retiré.')
      if (edition?.route.domain === r.domain) edition = null
      await chargerRoutes()
    } catch (e) { notify.error(e, 'L’enregistrement DNS n’a pas pu être retiré') } finally { busy = '' }
  }

  async function supprimerRoute(r: Route) {
    if (!(await confirmer({ titre: `Supprimer la route ${r.domain}${r.path_prefix} ?`, message: `Le proxy public cesse d’envoyer ce domaine vers ${nom}.`, action: 'Supprimer', destructif: true }))) return
    busy = `route${r.id}`
    try {
      await quaiApi.supprimerRoute(r.id)
      notify.ok('Route supprimée.')
      if (edition?.route.id === r.id) edition = null
      await chargerRoutes()
    } catch (e) { notify.error(e, 'La route n’a pas pu être supprimée') } finally { busy = '' }
  }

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

  async function reprendre() {
    if (!service) return
    const message = service.strategy === 'bleu-vert'
      ? 'Quai démarre son conteneur à côté de celui de Dokploy, attend sa santé, bascule la cible du proxy si le service est routé, puis arrête le conteneur Dokploy sans le supprimer.'
      : 'Le conteneur Dokploy est arrêté d’abord (gardé, pas supprimé), puis Quai crée et démarre le sien : le service est coupé le temps du démarrage. En cas d’échec, le conteneur Dokploy est redémarré.'
    if (!(await confirmer({ titre: `Reprendre ${nom} ?`, message, action: 'Reprendre' }))) return
    busy = 'reprendre'
    try {
      const { deployment } = await quaiApi.reprendre(nom)
      historique = [deployment, ...historique]
      choisi = deployment.id
      onglet = 'deploiements'
    } catch (e) { notify.error(e, 'La reprise n’a pas pu être lancée') } finally { busy = '' }
  }

  async function rendre() {
    const ok = await confirmer({ titre: `Rendre ${nom} à Dokploy ?`, message: 'Les conteneurs de Quai sont arrêtés et supprimés, le conteneur Dokploy est redémarré et la cible du proxy revient sur lui. Le service reste déclaré dans Quai, arrêté.', action: 'Rendre à Dokploy', destructif: true })
    if (!ok) return
    busy = 'rendre'
    try {
      service = await quaiApi.rendre(nom)
      notify.ok('Service rendu à Dokploy.')
      void load()
    } catch (e) { notify.error(e, 'Le service n’a pas pu être rendu à Dokploy') } finally { busy = '' }
  }

  async function liberer() {
    const ok = await confirmer({ titre: `Supprimer le conteneur Dokploy de ${nom} ?`, message: `${origines.map((c) => c.name).join(', ')} sera supprimé : plus de retour possible à Dokploy pour ce service. Ses volumes sont gardés.`, action: 'Supprimer le conteneur', destructif: true })
    if (!ok) return
    busy = 'liberer'
    try {
      service = await quaiApi.liberer(nom)
      notify.ok('Conteneur Dokploy supprimé.')
      void load()
    } catch (e) { notify.error(e, 'Le conteneur Dokploy n’a pas pu être supprimé') } finally { busy = '' }
  }

  function fini(d: Deploiement) {
    historique = historique.map((h) => (h.id === d.id ? d : h))
    void load()
    if (droits.piloter) void chargerTags()
  }
</script>

{#snippet apercu(p: PlanDns)}
  <div class="qa-plan">
    <p class="qa-petit">{resumePlan(p)}{p.zone ? ` Certificat par défi ${p.certificate === 'dns-01' ? 'DNS-01' : 'HTTP-01'}.` : ''}</p>
    {#each lignesPlan(p) as l, i (i)}
      <div class="qa-plan-ligne"><span class="v-tag {l.tone}">{l.label}</span><span class="v-mono">{l.type}</span><span class="v-mono qa-casse">{#if l.ancien}<s>{l.ancien}</s> → {/if}{l.contenu}</span>{#if l.nonGere}<span class="v-tag att">non géré par Quai</span>{/if}</div>
    {/each}
    {#each p.warnings as w, i (i)}
      <div class="qa-avert" class:qa-avert--fort={w.code === 'proxied_http01'} role="status"><Icon name="alerte" size={16} /><span>{w.message}</span></div>
    {/each}
    {#if p.needs_confirm}<p class="v-note">Un enregistrement existant n’est pas géré par Quai : une confirmation sera demandée avant de le remplacer.</p>{/if}
  </div>
{/snippet}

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
      {#if droits.piloter || droits.administrer}
        <div class="qa-actions">
          {#if droits.administrer}<a class="plbls-button plbls-button--contour" href={hrefs.quai('service-modifier', nom)}><Icon name="reglages" size={16} /> Modifier</a>{/if}
          {#if droits.piloter && origineActive && !actifs}
            <span class="v-tag info">Servi par Dokploy</span>
          {:else if droits.piloter && (service.desired_state === 'stopped' || !actifs)}
            <button class="plbls-button plbls-button--contour" disabled={!!busy} onclick={() => void action('demarrer')}>Démarrer</button>
          {:else if droits.piloter}
            <button class="plbls-button plbls-button--contour" disabled={!!busy} onclick={() => void action('redemarrer')}>Redémarrer</button>
            <button class="plbls-button plbls-button--contour plbls-button--danger" disabled={!!busy} onclick={() => void action('arreter')}>Arrêter</button>
          {/if}
        </div>
      {/if}
    </header>

    {#each ecarts as e, i (i)}
      <div class="plbls-alert" role="status"><p class="plbls-alert__corps">{e.message}</p></div>
    {/each}

    {#if origines.length}
      <section class="qa-carte qa-origine" aria-labelledby="qa-titre-origine">
        <div class="qa-origine-tete">
          <div class="qa-origine-texte">
            <h3 id="qa-titre-origine" class="v-titre qa-petit-titre">Conteneur Dokploy</h3>
            <p class="v-note">
              {#if origineActive && !actifs}Le service est encore servi par la stack Dokploy{service.origin ? ` (${service.origin.project}/${service.origin.service})` : ''}. Reprendre lance le conteneur de Quai et arrête celui-ci, sans le supprimer.
              {:else if origineActive}Le conteneur Dokploy tourne à côté de celui de Quai.
              {:else}Arrêté et gardé : « Rendre à Dokploy » le redémarre. Une fois la reprise vérifiée, il peut être supprimé.{/if}
            </p>
          </div>
          <div class="qa-actions">
            {#if droits.piloter && origineActive && !actifs}<button class="plbls-button" disabled={!!busy || !!enCours} onclick={() => void reprendre()}>Reprendre</button>{/if}
            {#if droits.piloter && (actifs || !origineActive)}<button class="plbls-button plbls-button--contour" disabled={!!busy || !!enCours} onclick={() => void rendre()}>Rendre à Dokploy</button>{/if}
            {#if droits.administrer}<button class="plbls-button plbls-button--contour plbls-button--danger" disabled={!!busy || !!enCours || origineActive} title={origineActive ? 'Il tourne encore : reprendre le service d’abord' : undefined} onclick={() => void liberer()}>Supprimer le conteneur Dokploy</button>{/if}
          </div>
        </div>
        <div class="qa-table-cadre qa-table-plate">
          <table class="qa-table">
            <thead><tr><th scope="col">Nom</th><th scope="col">État</th><th scope="col">Santé</th><th scope="col">Image</th></tr></thead>
            <tbody>
              {#each origines as c (c.id)}
                <tr><td class="v-mono">{c.name}</td><td><span class="qa-etat"><span class="qa-pastille qa-pastille--{c.state === 'running' ? 'ok' : ''}" aria-hidden="true"></span>{c.status || c.state}</span></td><td>{c.health ?? '—'}</td><td class="v-mono">{c.image}</td></tr>
              {/each}
            </tbody>
          </table>
        </div>
      </section>
    {/if}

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
                  <span class="v-mono">{h.kind === 'takeover' ? 'Reprise · ' : ''}{h.tag}{h.id === place ? ' · en place' : ''}</span>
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
    {:else if onglet === 'logs'}
      <QuaiLogs {nom} conteneurs={nomsConteneurs} administrer={droits.administrer} />
    {:else if onglet === 'metriques'}
      <QuaiMetriques {nom} />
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
          <dt>Réseaux</dt><dd class="v-mono">{#each service.networks ?? [] as n, i (n)}{i ? ', ' : ''}{n}{#if reseauxAdoptes?.has(n)} <span class="v-tag info">adopté</span>{/if}{:else}aucun{/each}</dd>
          <dt>Ports</dt><dd class="v-mono">{service.ports?.map((p) => `${p.ip ?? '127.0.0.1'}:${p.host}${p.host_end ? `-${p.host_end}` : ''} → ${p.container}${p.container_end ? `-${p.container_end}` : ''}/${p.protocol ?? 'tcp'}`).join(', ') || 'aucun'}</dd>
          {#if service.depends_on?.length}<dt>Dépendances</dt><dd class="v-mono">{service.depends_on.map((d) => `${d.service} (${d.condition ?? 'started'})`).join(', ')}</dd>{/if}
          {#if service.user}<dt>Utilisateur</dt><dd class="v-mono">{service.user}</dd>{/if}
          {#if service.cap_drop?.length}<dt>Capacités retirées</dt><dd class="v-mono">{service.cap_drop.join(', ')}</dd>{/if}
          {#if service.cap_add?.length}<dt>Capacités ajoutées</dt><dd class="v-mono">{service.cap_add.join(', ')}</dd>{/if}
          {#if service.no_new_privileges}<dt>no-new-privileges</dt><dd>oui</dd>{/if}
          {#if service.read_only}<dt>Racine</dt><dd>lecture seule</dd>{/if}
          {#if service.tmpfs?.length}<dt>tmpfs</dt><dd class="v-mono">{service.tmpfs.join(', ')}</dd>{/if}
          {#each service.files ?? [] as f (f.target)}<dt>Fichier</dt><dd class="v-mono">{f.target} · {f.content.length} o · {(f.mode ?? 0o444).toString(8)}</dd>{/each}
          {#if service.origin}<dt>Origine Compose</dt><dd class="v-mono">{service.origin.project}/{service.origin.service}</dd>{/if}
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
            <thead><tr><th scope="col">Domaine</th><th scope="col">Port</th><th scope="col">Cible</th><th scope="col">Websockets</th><th scope="col">DNS</th><th scope="col">Disponibilité</th>{#if droits.administrer}<th scope="col"><span class="plbls-sr-only">Actions</span></th>{/if}</tr></thead>
            <tbody>
              {#each routes as r (r.id)}
                {@const d = dnsRoute(r)}
                <tr>
                  <td class="v-mono">{r.domain}{r.path_prefix}</td><td class="v-mono">{r.port}</td><td class="v-mono">{r.target ?? 'aucune'}</td><td>{r.websockets === false ? 'non' : 'oui'}</td>
                  <td><span class="v-tag {d.tone}">{d.label}</span></td>
                  <td>{#if sondes}{@const sd = sondeDuDomaine(sondes, r.domain)}{#if sd}<a href={hrefs.quai('sondes', String(sd.id))}>{disponibilite(sd.uptime['24h'])} sur 24 h</a>{:else}{#if droits.administrer}<a class="qa-petit" href={hrefs.quai('sondes', `nouvelle:${r.domain}`)}>Créer une sonde</a>{:else}<span class="qa-petit">aucune sonde</span>{/if}{/if}{/if}</td>
                  {#if droits.administrer}
                    <td class="qa-droite">
                      <div class="qa-actions-ligne">
                        {#if dns?.configured}<button class="plbls-button plbls-button--compact plbls-button--contour" aria-expanded={edition?.route.id === r.id} disabled={!!busy} onclick={() => ouvrirDns(r)}>{r.dns?.managed ? 'Mettre à jour le DNS' : 'Créer l’enregistrement DNS'}</button>{/if}
                        {#if r.dns?.managed}<button class="plbls-button plbls-button--compact plbls-button--discret" disabled={!!busy} onclick={() => void retirerDns(r)}>Retirer le DNS</button>{/if}
                        <button class="plbls-button plbls-button--compact plbls-button--discret plbls-button--danger" disabled={!!busy} onclick={() => void supprimerRoute(r)}>Supprimer</button>
                      </div>
                    </td>
                  {/if}
                </tr>
                {#if edition?.route.id === r.id}
                  <tr>
                    <td colspan="7">
                      <div class="qa-pile">
                        <label class="plbls-field qa-champ"><span class="plbls-field__label">Enregistrement de {r.domain}</span>
                          <select class="plbls-select" bind:value={edition.proxied} onchange={() => void planEdition()}>
                            <option value={false}>DNS seul (le trafic va directement au VPS)</option>
                            <option value={true}>Proxied par Cloudflare</option>
                          </select>
                        </label>
                        {#if edition.erreur}<p class="v-note qa-erreur">{edition.erreur}</p>{:else if edition.plan}{@render apercu(edition.plan)}{:else}<Loader />{/if}
                        <div class="qa-actions">
                          <button class="plbls-button plbls-button--compact" disabled={!!busy || !edition.plan?.zone} onclick={() => void validerEdition()}>{edition.plan?.needs_confirm ? 'Remplacer et appliquer' : 'Appliquer'}</button>
                          <button class="plbls-button plbls-button--compact plbls-button--discret" onclick={() => (edition = null)}>Annuler</button>
                        </div>
                      </div>
                    </td>
                  </tr>
                {/if}
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
      {#if droits.administrer}
        <form class="qa-carte qa-pile qa-ajout-route" onsubmit={(e) => { e.preventDefault(); void ajouterRoute() }}>
          <h3 class="v-titre qa-petit-titre">Ajouter un domaine</h3>
          <div class="qa-champs">
            <label class="plbls-field qa-champ qa-champ--large"><span class="plbls-field__label">Domaine</span>
              <input class="plbls-input v-mono" bind:value={ajout.domaine} required autocomplete="off" spellcheck="false" placeholder="app.plbls.fr" />
            </label>
            <label class="plbls-field qa-champ"><span class="plbls-field__label">Préfixe de chemin (facultatif)</span>
              <input class="plbls-input v-mono" bind:value={ajout.prefixe} autocomplete="off" spellcheck="false" placeholder="/" />
            </label>
            <label class="plbls-field qa-champ qa-champ--port"><span class="plbls-field__label">Port du conteneur</span>
              <input class="plbls-input v-mono" type="number" min="1" max="65535" bind:value={ajout.port} required />
            </label>
          </div>
          {#if dns?.configured}
            <label class="plbls-checkbox">
              <input class="plbls-checkbox__input" type="checkbox" bind:checked={ajout.avecDns} />
              <span class="plbls-checkbox__case"></span>
              <span class="plbls-checkbox__texte">Créer l’enregistrement DNS</span>
            </label>
            {#if ajout.avecDns}
              <label class="plbls-field qa-champ"><span class="plbls-field__label">Mode</span>
                <select class="plbls-select" bind:value={ajout.proxied}>
                  <option value={false}>DNS seul (le trafic va directement au VPS)</option>
                  <option value={true}>Proxied par Cloudflare</option>
                </select>
              </label>
              {#if planAJour}
                {#if planErreur}<p class="v-note qa-erreur">{planErreur}</p>{:else if plan}{@render apercu(plan)}{/if}
              {/if}
            {/if}
          {:else if dns}
            <p class="v-note">Fournisseur DNS non configuré : la route sera ajoutée sans enregistrement DNS (<a href={hrefs.quai('dns')}>voir DNS</a>).</p>
          {/if}
          <div class="qa-actions">
            <button type="submit" class="plbls-button" disabled={!!busy || !ajoutValide}>{avecDns && !planAJour ? 'Voir l’aperçu DNS' : 'Ajouter le domaine'}</button>
          </div>
        </form>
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
                <tr><td class="v-mono">{v.source}{#if volumesAdoptes?.has(v.source)} <span class="v-tag info" title="Volume repris de Dokploy : sa suppression est refusée tant qu’il n’est pas libéré">adopté</span>{/if}</td><td class="v-mono">{v.target}</td><td>{v.read_only ? 'lecture seule' : 'lecture et écriture'}</td></tr>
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
  .qa-actions { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; }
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
  .qa-origine { display: flex; flex-direction: column; gap: 14px; }
  .qa-origine-tete { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: flex-start; justify-content: space-between; }
  .qa-origine-texte { flex: 1 1 320px; display: flex; flex-direction: column; gap: 4px; }
  .qa-origine-texte p { margin: 0; }
  .qa-table-plate { box-shadow: none; border: 1px solid var(--trait); }
  .qa-droite { text-align: right; }
  .qa-actions-ligne { display: flex; flex-wrap: wrap; gap: 6px; justify-content: flex-end; }
  .qa-ajout-route { margin-top: var(--espace-4); }
  .qa-champs { display: flex; flex-wrap: wrap; gap: var(--espace-3); }
  .qa-champs .qa-champ { flex: 1 1 180px; }
  .qa-champs .qa-champ--large { flex: 2 1 260px; }
  .qa-champs .qa-champ--port { flex: 0 1 140px; }
  .qa-plan { display: flex; flex-direction: column; gap: 6px; }
  .qa-plan p { margin: 0; }
  .qa-plan-ligne { display: flex; flex-wrap: wrap; gap: 10px; align-items: baseline; padding: 6px 0; border-top: 1px solid var(--trait); font-size: 13px; }
  .qa-casse { overflow-wrap: anywhere; min-width: 0; }
  .qa-avert { display: flex; gap: var(--espace-2); align-items: flex-start; padding: 10px 14px; border-radius: var(--r); background: var(--papier-2); color: var(--encre-2); font-size: 13px; }
  .qa-avert--fort { background: var(--attention-fond); color: var(--attention); }
  .qa-erreur { color: var(--danger); }
  :global(.qa-console) { max-height: 320px; overflow: auto; padding: 16px 18px; border-radius: var(--r); background: var(--dock-fond); color: var(--dock-texte); font-family: var(--f-mono); font-size: 12.5px; line-height: 1.7; }
  :global(.qa-console-ligne) { white-space: pre-wrap; overflow-wrap: anywhere; }
  :global(.qa-console-heure) { opacity: 0.6; }
  :global(.qa-console-ligne--dgr) { color: color-mix(in srgb, var(--danger) 55%, var(--dock-texte)); }
  :global(.qa-console-ligne--att) { color: color-mix(in srgb, var(--attention) 50%, var(--dock-texte)); }
  :global(.qa-console-ligne--ok) { color: color-mix(in srgb, var(--ok) 50%, var(--dock-texte)); }
  :global(.qa-segments) { display: inline-flex; flex-wrap: wrap; gap: 2px; padding: 3px; border-radius: var(--r-p); background: var(--papier-2); }
  :global(.qa-segment) { min-height: 36px; padding: 0 14px; border: 0; border-radius: var(--r-p); background: none; color: var(--encre-2); font: inherit; font-size: 14px; cursor: pointer; }
  :global(.qa-segment[aria-pressed='true']) { background: var(--surface); color: var(--encre); font-weight: 600; box-shadow: var(--o1); }
  :global(.qa-segment:focus-visible) { outline: none; box-shadow: var(--anneau); }
</style>
