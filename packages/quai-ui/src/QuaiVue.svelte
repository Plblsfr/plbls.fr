<script lang="ts">
  import Icon from './Icon.svelte'
  import Loader from './Loader.svelte'
  import { hrefs, notify } from './hote'
  import QuaiSurveillanceVue from './QuaiSurveillanceVue.svelte'
  import { alertesApi, bandeauMiseAJour, resumeAlertes, type ListeAlertes, type MiseAJour } from './alertes'
  import { domainesParService, ecartInfo, etatService, filtrerServices, nomStrategie, origineEnMarche, quaiApi, resumeServeur, resumeVueSauvegardes, type Reconciliation, type ResumeSauvegardes, type Route, type Services, type DroitsQuai } from './quai'

  let { droits }: { droits: DroitsQuai } = $props()

  let liste = $state.raw<Services | null>(null)
  let recon = $state.raw<Reconciliation | null>(null)
  let routes = $state.raw<Route[]>([])
  let version = $state('')
  let sauvegardes = $state.raw<ResumeSauvegardes | null>(null)
  let failed = $state(false)
  let loading = $state(false)
  let requete = $state('')
  let enAlerte = $state.raw<ListeAlertes | null>(null)
  let maj = $state.raw<MiseAJour | null>(null)

  const ecarts = $derived(recon?.drifts ?? [])
  const alertes = $derived(ecarts.filter((e) => ecartInfo(e).tone !== 'info'))
  const dokploy = $derived([...new Set(ecarts.filter((e) => e.kind === 'legacy_running' && e.service).map((e) => e.service as string))])
  const domaines = $derived(domainesParService(routes))
  const resume = $derived(resumeServeur(liste, recon))
  const visibles = $derived(liste ? filtrerServices(liste.services, domaines, requete) : [])
  const backups = $derived(resumeVueSauvegardes(sauvegardes))
  const bilanAlertes = $derived(enAlerte?.firing ? resumeAlertes(enAlerte) : null)
  const bandeau = $derived(bandeauMiseAJour(maj))

  async function load() {
    loading = true
    try {
      const [s, r, p] = await Promise.all([quaiApi.services(), quaiApi.reconciliation().catch(() => null), quaiApi.routes().catch(() => ({ routes: [] }))])
      liste = s
      recon = r
      routes = p.routes
      failed = false
    } catch (e) { failed = true; notify.error(e, 'L’état du serveur est indisponible') } finally { loading = false }
    quaiApi.sante().then((h) => (version = h.version), () => {})
    quaiApi.sauvegardes().then((r) => (sauvegardes = r), () => (sauvegardes = null))
    alertesApi.alertes('firing', 50).then((r) => (enAlerte = r), () => (enAlerte = null))
    alertesApi.miseAJour().then((r) => (maj = r), () => (maj = null))
  }
  $effect(() => { void load() })
</script>

<div class="film-page qa-page">
  {#if !liste}
    {#if failed}
      <div class="v-empty"><Icon name="alerte" size={28} /><p class="v-note">L’état du serveur n’a pas pu être lu.</p><button class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => void load()}>Réessayer</button></div>
    {:else}
      <Loader />
    {/if}
  {:else}
    <header class="qa-tete">
      <div class="qa-tete-texte">
        {#if version}<span class="v-mono v-note">Quai {version}{recon ? ` · vérifié à ${new Date(recon.checked_at).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })}` : ''}</span>{/if}
        <h2 class="v-titre qa-grand">{resume.titre}</h2>
        <p class="qa-sous">{resume.detail}</p>
      </div>
      <div class="qa-tete-actions">
        {#if droits.administrer}
          <a class="plbls-button" href={hrefs.quai('service-nouveau')}><Icon name="plus" size={16} /> Nouveau service</a>
          <a class="plbls-button plbls-button--contour" href={hrefs.quai('import')}><Icon name="telecharge" size={16} /> Importer depuis Dokploy</a>
        {/if}
        <button class="plbls-button plbls-button--contour" disabled={loading} onclick={() => void load()}><Icon name="actualise" size={16} /> Actualiser</button>
      </div>
    </header>

    {#if alertes.length || dokploy.length || bilanAlertes || bandeau}
      <section aria-label="Écarts en cours" class="qa-alertes">
        {#if bilanAlertes}
          <div class="qa-alerte qa-alerte--{bilanAlertes.tone}">
            <Icon name="cloche" size={20} />
            <div class="grow"><strong>{bilanAlertes.titre}</strong>{bilanAlertes.detail ? ` · ${bilanAlertes.detail}` : ''}</div>
            <a href={hrefs.quai('alertes')}>Voir les alertes</a>
          </div>
        {/if}
        {#if bandeau}
          <div class="qa-alerte qa-alerte--info">
            <Icon name="telecharge" size={20} />
            <div class="grow"><strong>{bandeau.titre}</strong> · {bandeau.detail}</div>
            {#if bandeau.url}<a href={bandeau.url} target="_blank" rel="noopener noreferrer">Voir la release</a>{/if}
          </div>
        {/if}
        {#if dokploy.length}
          <div class="qa-alerte qa-alerte--info">
            <Icon name="boite" size={20} />
            <div class="grow"><strong>Dokploy</strong> · {dokploy.length > 1 ? `${dokploy.length} services sont encore servis` : '1 service est encore servi'} par un conteneur de la stack Dokploy : {dokploy.join(', ')}. Chaque fiche permet de le reprendre.</div>
          </div>
        {/if}
        {#each alertes as e, i (i)}
          {@const info = ecartInfo(e)}
          <div class="qa-alerte qa-alerte--{info.tone}">
            <Icon name="alerte" size={20} />
            <div class="grow"><strong>{e.service ?? e.container ?? 'Docker'}</strong> · {info.label.toLocaleLowerCase('fr')} : {e.message}</div>
            {#if e.service && liste.services.some((s) => s.name === e.service)}<a href={hrefs.quai('service', e.service)}>Voir le service</a>{/if}
          </div>
        {/each}
      </section>
    {/if}

    <QuaiSurveillanceVue />

    {#if backups}
      <a class="qa-backups" href={hrefs.quai('backups')}>
        <span class="qa-pastille qa-pastille--{backups.tone}" aria-hidden="true"></span>
        <span class="grow"><strong>{backups.titre}</strong> · {backups.detail}</span>
        <span class="qa-backups-lien">Backups →</span>
      </a>
    {/if}

    <section aria-labelledby="qa-titre-services" class="qa-bloc">
      <div class="qa-bloc-tete">
        <h2 id="qa-titre-services" class="v-titre qa-moyen">Services</h2>
        <label class="qa-filtre">Filtrer <input class="plbls-input" type="search" placeholder="nom, image, domaine" bind:value={requete} /></label>
      </div>
      {#if !liste.services.length}
        <div class="qa-vide">
          <p class="v-note">Aucun service déclaré.{droits.administrer ? ' Déclarez-en un, ou reprenez une stack Compose de Dokploy.' : ''}</p>
          {#if droits.administrer}
            <div class="qa-tete-actions">
              <a class="plbls-button plbls-button--compact" href={hrefs.quai('service-nouveau')}><Icon name="plus" size={14} /> Nouveau service</a>
              <a class="plbls-button plbls-button--compact plbls-button--contour" href={hrefs.quai('import')}>Importer depuis Dokploy</a>
            </div>
          {/if}
        </div>
      {:else}
        <div class="qa-table-cadre">
          <table class="qa-table">
            <thead>
              <tr><th scope="col">Service</th><th scope="col">État</th><th scope="col">Version</th><th scope="col">Stratégie</th><th scope="col"><span class="plbls-sr-only">Actions</span></th></tr>
            </thead>
            <tbody>
              {#each visibles as s (s.name)}
                {@const etat = etatService(s, ecarts)}
                <tr>
                  <td><a class="qa-nom" href={hrefs.quai('service', s.name)}>{s.name}</a>{#if origineEnMarche(s)} <span class="v-tag info" title="Un conteneur de la stack Dokploy sert encore ce service">Dokploy</span>{/if}<div class="v-mono qa-petit">{(domaines.get(s.name) ?? []).join(', ') || 'interne'}</div></td>
                  <td><span class="qa-etat"><span class="qa-pastille qa-pastille--{etat.tone}" aria-hidden="true"></span>{etat.label}</span></td>
                  <td class="v-mono">{s.tag}</td>
                  <td class="v-mute">{nomStrategie(s.strategy)}</td>
                  <td class="qa-droite"><a class="plbls-button plbls-button--compact plbls-button--contour" href={hrefs.quai('service', s.name)}>{droits.piloter ? 'Déployer' : 'Ouvrir'}</a></td>
                </tr>
              {:else}
                <tr><td colspan="5" class="v-note">Aucun service ne correspond.</td></tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    </section>
  {/if}
</div>

<style>
  :global(.qa-page) { max-width: 1180px; width: 100%; box-sizing: border-box; margin: 0 auto; }
  .qa-tete { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: flex-end; justify-content: space-between; }
  .qa-tete-texte { display: flex; flex-direction: column; gap: 6px; }
  .qa-grand { font-size: clamp(28px, 5vw, 44px); }
  .qa-sous { margin: 0; color: var(--encre-2); font-size: 16px; }
  :global(.qa-moyen) { font-size: 22px; }
  .qa-alertes { display: flex; flex-direction: column; gap: var(--espace-2); }
  .qa-alerte { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: center; padding: 14px 18px; border-radius: var(--r-l); background: var(--attention-fond); color: var(--attention); }
  .qa-alerte strong { color: inherit; }
  .qa-alerte a { color: inherit; font-weight: 600; }
  .qa-alerte--dgr { background: var(--danger-fond); color: var(--danger); }
  .qa-alerte--info { background: var(--info-fond); color: var(--info); }
  .qa-tete-actions { display: flex; flex-wrap: wrap; gap: 10px; }
  .qa-vide { display: flex; flex-direction: column; gap: var(--espace-3); align-items: flex-start; padding: 22px; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); }
  .qa-vide p { margin: 0; }
  .qa-backups { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: center; padding: 14px 18px; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); color: var(--encre); font-size: 14px; text-decoration: none; }
  .qa-backups:hover .qa-backups-lien { text-decoration: underline; }
  .qa-backups:focus-visible { outline: none; box-shadow: var(--anneau); }
  .qa-backups-lien { color: var(--rose-texte); font-weight: 600; }
  .qa-bloc { display: flex; flex-direction: column; gap: 14px; }
  .qa-bloc-tete { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: center; justify-content: space-between; }
  .qa-filtre { display: flex; gap: var(--espace-2); align-items: center; font-size: 14px; color: var(--encre-2); }
  .qa-filtre input { width: 220px; border-radius: var(--r-p); }
  :global(.qa-table-cadre) { overflow-x: auto; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); }
  :global(.qa-table) { width: 100%; border-collapse: collapse; font-size: 14px; }
  :global(.qa-table th) { padding: 14px 12px; text-align: left; font-weight: 500; color: var(--gris); }
  :global(.qa-table td) { padding: 12px; border-top: 1px solid var(--trait); vertical-align: middle; }
  :global(.qa-table :is(th, td):first-child) { padding-left: 20px; }
  :global(.qa-table :is(th, td):last-child) { padding-right: 20px; }
  .qa-table { min-width: 640px; }
  .qa-nom { color: var(--encre); font-weight: 600; text-decoration: none; }
  .qa-nom:hover { text-decoration: underline; }
  :global(.qa-petit) { font-size: 12px; color: var(--gris); }
  :global(.qa-etat) { display: inline-flex; gap: var(--espace-2); align-items: center; }
  :global(.qa-pastille) { flex: none; width: 8px; height: 8px; border-radius: 50%; background: var(--gris-2); }
  :global(.qa-pastille--ok) { background: var(--ok); }
  :global(.qa-pastille--att) { background: var(--attention); }
  :global(.qa-pastille--dgr) { background: var(--danger); }
  :global(.qa-pastille--info) { background: var(--info); }
  .qa-droite { text-align: right; }
</style>
