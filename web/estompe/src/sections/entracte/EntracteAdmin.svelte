<script lang="ts">
  import { Attente, Icon, saisir, EtatVide, Segments, type OptionSegment, Bouton, ChampRecherche, sansAccents } from '@plbls/ui-svelte'
  import { entracteApi, filmsApi } from '../../lib/api'
  import PersonneCompte from '../../components/PersonneCompte.svelte'
  import { app } from '../../lib/store.svelte'
  import { Lecture } from '../../lib/lecture.svelte'
  import { messageOf, notify } from '../../lib/ui'
  import { garderPlace } from '../../lib/place.svelte'
  import { fermableParRetour } from '../../lib/retour'
  import { hrefs, router } from '../../lib/route.svelte'
  import AcceptModal from './AcceptModal.svelte'
  import ArrCatalog from './ArrCatalog.svelte'
  import ArrDownloads from './ArrDownloads.svelte'
  import ArrMissing from './ArrMissing.svelte'
  import ArrReleases from './ArrReleases.svelte'
  import ArrSheet from './ArrSheet.svelte'
  import { titleLabel, titleOf, trackRequest, type ArrError, type ArrQueueItem, type ArrService, type ArrTitle, type ReleaseTarget } from './arr'
  import { reasonLabel, type FilmReject } from './films'
  import EntractePoster from './EntractePoster.svelte'
  import { films } from './films.svelte'
  import EntracteActivite from './EntracteActivite.svelte'
  import EntracteIntros from './EntracteIntros.svelte'
  import { failedSends, folderKept, seasonsLabel, sourceLabel, stateLabel, stateTone, type EntracteRequest, type EntracteStatus, type RequestState } from './entracte'

  const RUBRIQUES = ['demandes', 'telechargements', 'manquants', 'catalogue', 'ecartes', 'intros', 'activite'] as const
  type Rubrique = (typeof RUBRIQUES)[number]
  const adresse = $derived(router.page.name === 'films' ? router.page : { id: undefined, detail: undefined })
  let derniere: Rubrique = 'demandes'
  const tab = $derived<Rubrique>(adresse.id === 'fiche' ? derniere : (RUBRIQUES.find((r) => r === adresse.id) ?? 'demandes'))
  $effect(() => { derniere = tab })
  const choisir = (r: Rubrique) => router.remplacer(hrefs.films('admin', r))
  const etat = $derived(router.parametre('etat'))
  const filtre = $derived<'' | RequestState>(etat === 'toutes' ? '' : ((etat || 'en_attente') as RequestState))
  const requester = $derived(router.parametre('q'))
  let requests = $state<EntracteRequest[] | null>(null)
  let failed = $state<EntracteRequest[]>([])
  const lectureEcartes = new Lecture<FilmReject[]>(async () => (await filmsApi.rejects()).items, 'Impossible de lire les fichiers écartés pour le moment.')
  const rejected = $derived(lectureEcartes.data)
  const lectureEtat = new Lecture<EntracteStatus>(() => entracteApi.status(), 'Impossible de lire l’état d’Entracte pour le moment.')
  const status = $derived(lectureEtat.data)
  let panneDemandes = $state('')
  let panneTitres = $state('')
  let panneFile = $state('')
  let busy = $state('')
  let accepting = $state<EntracteRequest | null>(null)
  let titles = $state<ArrTitle[] | null>(null)
  let titleErrors = $state<ArrError[]>([])
  let queue = $state<ArrQueueItem[] | null>(null)
  let queueErrors = $state<ArrError[]>([])
  const sheet = $derived.by(() => {
    const [service, id] = adresse.id === 'fiche' ? (adresse.detail ?? '').split('-') : []
    return (service === 'radarr' || service === 'sonarr') && Number(id) ? { service: service as ArrService, id: Number(id) } : null
  })
  let releases = $state<ReleaseTarget | null>(null)

  const RAFRAICHIR = 15_000
  const arrOn = $derived(!!status && (status.configured.radarr || status.configured.sonarr))
  const SUIVI = { downloading: ['Téléchargement', 'info'], missing: ['Sans téléchargement', 'att'], blocked: ['Bloqué', 'dgr'] } as const

  async function loadTitles() {
    try {
      const r = await entracteApi.arrTitles()
      titles = r.items
      titleErrors = r.errors
      panneTitres = ''
    } catch (e) { panneTitres = messageOf(e, 'Impossible de lire le catalogue pour le moment.') }
  }
  async function loadQueue() {
    try {
      const r = await entracteApi.arrQueue()
      queue = r.items
      queueErrors = r.errors
      panneFile = ''
    } catch (e) { panneFile = messageOf(e, 'Impossible de lire les téléchargements pour le moment.') }
  }
  const reloadArr = () => Promise.all([loadTitles(), loadQueue()])
  $effect(() => { if (arrOn) void reloadArr() })
  $effect(() => {
    if (!arrOn || sheet || releases || (tab !== 'demandes' && tab !== 'telechargements')) return
    const minuteur = setInterval(() => { if (!document.hidden) void loadQueue() }, RAFRAICHIR)
    return () => clearInterval(minuteur)
  })

  const openSheet = (service: ArrService, id: number) => router.go(hrefs.films('admin', 'fiche', `${service}-${id}`))
  $effect(() => { if (releases) return fermableParRetour(() => (releases = null)) })
  const openReleases = (t: ReleaseTarget) => { releases = t }

  async function searchRequest(r: EntracteRequest, t: ArrTitle) {
    busy = r.id
    try {
      if (r.kind === 'series' && r.seasons?.length) for (const season of r.seasons) await entracteApi.arrSearch(t.service, { title: t.id, season })
      else await entracteApi.arrSearch(t.service, { title: t.id })
      notify.ok(`Recherche relancée pour « ${r.title} ».`)
    } catch (e) { notify.error(e, 'La recherche n’a pas pu être lancée') } finally { busy = '' }
  }

  function chooseRelease(r: EntracteRequest, t: ArrTitle) {
    if (t.service === 'radarr') openReleases({ service: 'radarr', title: t.id, label: titleLabel(t) })
    else if (r.seasons?.length === 1) openReleases({ service: 'sonarr', title: t.id, season: r.seasons[0], label: `${titleLabel(t)} · Saison ${r.seasons[0]}` })
    else openSheet(t.service, t.id)
  }

  const date = (s: string | null) => (s ? new Date(s).toLocaleString('fr-FR', { dateStyle: 'medium', timeStyle: 'short' }) : 'jamais')

  async function loadRequests() {
    try { requests = (await entracteApi.adminRequests({ state: filtre })).items; panneDemandes = '' } catch (e) { requests = null; panneDemandes = messageOf(e, 'Impossible de lire les demandes pour le moment.'); return }
    void loadFailed()
  }
  async function loadFailed() {
    try {
      failed = failedSends((await entracteApi.adminRequests({ state: 'acceptee' })).items)
      films.pending = (await entracteApi.adminRequests({ state: 'en_attente' })).items.length
    } catch { failed = [] }
  }
  const rubriques = $derived<OptionSegment<Rubrique>[]>([
    { valeur: 'demandes', label: 'Demandes' },
    ...(arrOn ? [{ valeur: 'telechargements' as const, label: 'Téléchargements', compte: queue?.length || undefined }, { valeur: 'manquants' as const, label: 'Manquants' }, { valeur: 'catalogue' as const, label: 'Catalogue' }] : []),
    { valeur: 'ecartes', label: 'Fichiers écartés' },
    { valeur: 'intros', label: 'Intros' },
    { valeur: 'activite', label: 'Activité' },
  ])
  let page = $state<HTMLElement>()
  $effect(() => {
    tab
    rubriques.length
    page?.querySelector('.adm-onglets [aria-pressed="true"]')?.scrollIntoView?.({ block: 'nearest', inline: 'center' })
  })
  const FILTRES: ['' | RequestState, string][] = [['en_attente', 'En attente'], ['acceptee', 'Acceptées'], ['refusee', 'Refusées'], ['disponible', 'Disponibles'], ['', 'Toutes']]
  const correspond = (r: EntracteRequest, q: string) => (r.requesters ?? []).some((x) => sansAccents(`${app.nomDuCompte(x.sub, x.name)} ${x.name}`).includes(q))
  const visibles = $derived((requests ?? []).filter((r) => !failed.some((f) => f.id === r.id) && (!requester.trim() || correspond(r, sansAccents(requester)))))
  $effect(() => { if (tab === 'demandes') { filtre; void loadRequests() } })
  $effect(() => { if (tab === 'ecartes') void lectureEcartes.lire() })
  void lectureEtat.lire()

  function accepted(out: EntracteRequest) {
    if (out.send_error) notify.fail(`Acceptée, mais l’envoi a échoué : ${out.send_error}`)
    else if (out.folder_kept) notify.fail(folderKept(out.title, out.kind === 'movie' ? 'Radarr' : 'Sonarr'))
    else notify.ok(`« ${out.title} » envoyé à ${out.kind === 'movie' ? 'Radarr' : 'Sonarr'}.`)
    void loadRequests()
  }

  async function refuse(r: EntracteRequest) {
    const reason = await saisir({ titre: `Refuser « ${r.title} »`, message: 'Le motif est envoyé aux personnes qui l’ont demandé.', action: 'Refuser', destructif: true, saisie: { label: 'Motif' } })
    if (reason === null) return
    if (!reason.trim()) { notify.fail('Le motif est obligatoire.'); return }
    busy = r.id
    try { await entracteApi.refuse(r.id, reason.trim()); notify.ok('Demande refusée.'); await loadRequests() } catch (e) { notify.error(e, 'La demande n’a pas pu être refusée') } finally { busy = '' }
  }

  async function sync() {
    try { await entracteApi.sync(); notify.ok('Synchronisation lancée.'); await lectureEtat.lire() } catch (e) { notify.error(e, 'Synchronisation impossible') }
  }
</script>

{#snippet demandeurs(r: EntracteRequest)}
  <span class="adm-demandeurs">{#each r.requesters ?? [] as x, i (x.sub ?? i)}<PersonneCompte sub={x.sub} nom={x.name || 'Quelqu’un'} />{/each}</span>
{/snippet}

{#if releases}
  <ArrReleases target={releases} onclose={() => (releases = null)} ondone={() => void loadQueue()} />
{:else if sheet}
  <ArrSheet service={sheet.service} id={sheet.id} queue={queue ?? []} onclose={() => router.remonter(hrefs.films('admin', tab))} onreleases={openReleases} onchanged={reloadArr} />
{:else}
<div class="film-page" bind:this={page} use:garderPlace>
  <div class="film-filters">
    <h2 class="v-titre film-filters-title">Administration d’Entracte</h2>
    {#if arrOn}<Bouton variante="contour" compact onclick={() => choisir('catalogue')}><Icon name="plus" size={14} /> Ajouter un titre</Bouton>{/if}
    <Bouton variante="contour" compact onclick={() => void sync()}><Icon name="actualise" size={14} /> Synchroniser maintenant</Bouton>
  </div>

  <section class="adm-etat" aria-label="État des services">
    {#if !status}
      <Attente erreur={lectureEtat.erreur} reessayer={lectureEtat.lire} texte="Lecture de l’état des services…" />
    {:else}
      {#each status.sync as s (s.source)}
        <div class="adm-carte" class:erreur={!!s.error}>
          <span class="v-eyebrow">{sourceLabel(s.source)}</span>
          <strong>{#if s.error}<Icon name="alerte" size={16} /> En erreur{:else}<span class="adm-point" aria-hidden="true"></span> Joignable{/if}</strong>
          {#if s.error}<span class="adm-carte-note" role="alert">{s.error}</span><span class="adm-carte-note">Ce qui est déjà synchronisé reste servi.</span>
          {:else}<span class="v-note">Dernière réussite : {date(s.succeeded_at)}</span>{/if}
        </div>
      {/each}
      <div class="adm-carte" class:erreur={!!status.transcoding.message}>
        <span class="v-eyebrow">Transcodage</span>
        <strong>{status.transcoding.active}</strong>
        <span class="v-note">Demandé : {status.transcoding.requested} · en cours : {status.transcoding.running}</span>
        {#if status.transcoding.message}<span class="adm-carte-note" role="alert">{status.transcoding.message}</span>{/if}
      </div>
    {/if}
  </section>

  <Segments class="adm-onglets" label="Rubrique" valeur={tab} onchange={choisir} options={rubriques} />

  {#if tab === 'demandes'}
    {#if failed.length}
      <section class="film-section">
        <h2 class="v-titre">Envoi en échec</h2>
        <ul class="adm-list adm-echecs">
          {#each failed as r (r.id)}
            <li class="adm-item">
            <span class="adm-art"><EntractePoster url={r.poster_url} title={r.title} seed={r.id} /></span>
            <span class="grow adm-body">
              <strong>{r.title}{r.year ? ` (${r.year})` : ''}</strong>
              <span class="v-note">{seasonsLabel(r)} · {date(r.created_at)}</span>
              {@render demandeurs(r)}
              {#if r.reason}<span class="v-note">Motif : {r.reason}</span>{/if}
              {#if r.send_error}<span class="v-note adm-err" role="alert"><Icon name="alerte" size={14} /> Envoi à {r.kind === 'movie' ? 'Radarr' : 'Sonarr'} en échec : {r.send_error}</span>{/if}
            </span>
            {#if r.state === 'en_attente' || r.state === 'acceptee'}
              <Bouton variante="contour" compact danger disabled={busy === r.id} onclick={() => void refuse(r)}>Refuser</Bouton>
            {/if}
            {#if r.state === 'en_attente' || (r.state === 'acceptee' && !r.sent)}
              <Bouton compact disabled={busy === r.id} onclick={() => (accepting = r)}>{r.state === 'acceptee' ? 'Renvoyer' : 'Accepter…'}</Bouton>
            {/if}
          </li>
          {/each}
        </ul>
      </section>
    {/if}
    <section class="film-section">
      <div class="film-filters">
        <h2 class="v-titre film-filters-title">Demandes</h2>
        <Segments class="adm-filtres" label="État" valeur={filtre} onchange={(v) => router.regler({ etat: v === 'en_attente' ? '' : v || 'toutes' })} options={FILTRES.map(([valeur, label]) => ({ valeur, label, compte: valeur === 'en_attente' && films.pending ? films.pending : undefined }))} />
        <ChampRecherche label="Personne qui demande" maxlength={60} bind:valeur={() => requester, (v) => router.regler({ q: v })} />
      </div>
      {#if !requests}
        <Attente erreur={panneDemandes} reessayer={loadRequests} texte="Lecture des demandes…" />
      {:else if !visibles.length}
        <EtatVide icone="ok">Aucune demande.</EtatVide>
      {:else}
        <ul class="adm-list">
          {#each visibles as r (r.id)}
            {@const suivi = trackRequest(r, titles ?? [], queue ?? [])}
            {@const titre = titleOf(r, titles ?? [])}
            <li class="adm-item">
            <span class="adm-art"><EntractePoster url={r.poster_url} title={r.title} seed={r.id} /></span>
            <span class="grow adm-body">
              <strong>{r.title}{r.year ? ` (${r.year})` : ''}</strong>
              <span class="v-note">{seasonsLabel(r)} · {date(r.created_at)}</span>
              {@render demandeurs(r)}
              {#if r.reason}<span class="v-note">Motif : {r.reason}</span>{/if}
              {#if r.send_error}<span class="v-note adm-err" role="alert"><Icon name="alerte" size={14} /> Envoi à {r.kind === 'movie' ? 'Radarr' : 'Sonarr'} en échec : {r.send_error}</span>{/if}
              {#if suivi.kind === 'downloading'}
                <span class="adm-suivi"><span class="adm-jauge" role="progressbar" aria-label={`Téléchargement de ${r.title}`} aria-valuemin="0" aria-valuemax="100" aria-valuenow={suivi.progress}><span style:width="{suivi.progress}%"></span></span><span class="adm-mono">{suivi.progress} %</span><span class="v-note">{suivi.note}</span></span>
              {:else if suivi.kind === 'missing'}
                <span class="v-note adm-att"><Icon name="cherche" size={14} /> {suivi.note}</span>
              {:else if suivi.kind === 'blocked'}
                <span class="v-note adm-err" role="alert"><Icon name="alerte" size={14} /> {suivi.note}</span>
              {/if}
            </span>
            {#if suivi.kind === 'none'}<span class="v-tag {stateTone(r.state)}">{stateLabel(r.state)}</span>{:else}<span class="v-tag {SUIVI[suivi.kind][1]}">{SUIVI[suivi.kind][0]}</span>{/if}
            {#if r.state === 'en_attente' || r.state === 'acceptee'}
              <Bouton variante="contour" compact danger disabled={busy === r.id} onclick={() => void refuse(r)}>Refuser</Bouton>
            {/if}
            {#if r.state === 'en_attente' || (r.state === 'acceptee' && !r.sent)}
              <Bouton compact disabled={busy === r.id} onclick={() => (accepting = r)}>{r.state === 'acceptee' ? 'Renvoyer' : 'Accepter…'}</Bouton>
            {/if}
            {#if suivi.kind === 'missing' && titre}
              <Bouton variante="contour" compact disabled={busy === r.id} onclick={() => void searchRequest(r, titre)}>Relancer la recherche</Bouton>
              <Bouton compact onclick={() => chooseRelease(r, titre)}>Choisir une release…</Bouton>
            {:else if suivi.kind === 'blocked'}
              <Bouton variante="contour" compact onclick={() => choisir('telechargements')}>Voir la file</Bouton>
            {/if}
            {#if titre && r.state !== 'refusee'}<Bouton variante="contour" compact aria-label={`Gérer ${r.title}`} onclick={() => openSheet(titre.service, titre.id)}>Gérer</Bouton>{/if}
          </li>
          {/each}
        </ul>
      {/if}
    </section>
  {:else if tab === 'telechargements'}
    <ArrDownloads {queue} panne={panneFile} errors={queueErrors} onreload={reloadArr} onsheet={openSheet} />
  {:else if tab === 'manquants'}
    <ArrMissing onsheet={openSheet} onreleases={openReleases} />
  {:else if tab === 'catalogue'}
    <ArrCatalog {titles} panne={panneTitres} errors={titleErrors} queue={queue ?? []} onsheet={openSheet} onreload={reloadArr} />
  {:else if tab === 'ecartes'}
    {#if !rejected}
      <Attente erreur={lectureEcartes.erreur} reessayer={lectureEcartes.lire} />
    {:else if !rejected.length}
      <EtatVide icone="ok">Aucun fichier écarté.</EtatVide>
    {:else}
      <ul class="adm-list">
        {#each rejected as f, i (i)}
          <li class="adm-item"><span class="grow adm-body"><strong class="v-ell">{f.name}</strong><span class="v-note">{reasonLabel(f.reason)} · {date(f.seen_at)}</span></span></li>
        {/each}
      </ul>
    {/if}
  {:else if tab === 'intros'}
    <EntracteIntros />
  {:else if tab === 'activite'}
    <EntracteActivite />
  {/if}
</div>
{/if}
{#if accepting}<AcceptModal request={accepting} onclose={() => (accepting = null)} ondone={(r) => { accepted(r); void reloadArr() }} />{/if}

