<script lang="ts">
  import { Attente, Icon, confirmer, EtatVide, Etiquette, Bouton } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { entracteApi } from '../../lib/api'
  import PersonneCompte from '../../components/PersonneCompte.svelte'
  import { app } from '../../lib/store.svelte'
  import { Lecture } from '../../lib/lecture.svelte'
  import { messageOf, notify } from '../../lib/ui'
  import { ago, coverage, cpuLabel, gauges, octets, personName as nomEntracte, runningEncodes, transcodeQuality, type ActivityHistoryItem, type ActivitySystem, type ActivityTasks, type ActivityTranscode, type ActivityUser, type ActivityUsers } from './activite'
  import { clock } from './films'

  const RAFRAICHIR = 5_000
  const personName = (u: ActivityUser | null | undefined) => app.nomDuCompte(u?.sub, nomEntracte(u))

  let tasks = $state<ActivityTasks | null>(null)
  let system = $state<ActivitySystem | null>(null)
  let users = $state<ActivityUsers | null>(null)
  let pannes = $state({ tasks: '', system: '', users: '' })
  let person = $state('')
  let busy = $state('')
  let now = $state(Date.now())
  const history = new Lecture<ActivityHistoryItem[]>(async () => (await entracteApi.activityHistory(person)).items, 'Impossible de lire l’historique pour le moment.')

  const jauges = $derived(system ? gauges(system) : [])
  const directes = $derived((tasks?.streams ?? []).filter((s) => s.transcode == null))
  const actifs = $derived((users?.items ?? []).filter((u) => u.active).length)
  const date = (s: string) => new Date(s).toLocaleString('fr-FR', { dateStyle: 'medium', timeStyle: 'short' })

  async function load() {
    const [t, s, u] = await Promise.allSettled([entracteApi.activityTasks(), entracteApi.activitySystem(), entracteApi.activityUsers()])
    if (t.status === 'fulfilled') tasks = t.value
    if (s.status === 'fulfilled') system = s.value
    if (u.status === 'fulfilled') users = u.value
    now = Date.now()
    const dire = (x: PromiseSettledResult<unknown>, phrase: string) => (x.status === 'rejected' ? messageOf(x.reason, phrase) : '')
    pannes = { tasks: dire(t, 'Impossible de lire ce qui tourne pour le moment.'), system: dire(s, 'Impossible de lire la charge du serveur pour le moment.'), users: dire(u, 'Impossible de lire les personnes pour le moment.') }
  }
  $effect(() => {
    void load()
    const minuteur = setInterval(() => { if (!document.hidden) void load() }, RAFRAICHIR)
    return () => clearInterval(minuteur)
  })
  $effect(() => { person; untrack(() => void history.recommencer()) })

  async function stop(t: ActivityTranscode) {
    const quoi = t.title?.name ?? 'ce transcodage'
    const qui = t.viewers.length ? ` La lecture de ${t.viewers.map(personName).join(', ')} s’arrête.` : ''
    if (!(await confirmer({ titre: `Arrêter le transcodage de « ${quoi} »`, message: `ffmpeg est arrêté et ses segments supprimés.${qui}`, action: 'Arrêter', destructif: true }))) return
    busy = `t${t.id}`
    try { await entracteApi.activityStopTranscode(t.id); notify.ok('Transcodage arrêté.') } catch (e) { notify.error(e, 'Le transcodage n’a pas pu être arrêté') } finally { busy = ''; await load() }
  }
</script>

<section class="adm-etat" aria-label="Charge du serveur">
  {#if !system}
    <Attente erreur={pannes.system} reessayer={load} />
  {:else}
    {#each jauges as g (g.label)}
      <div class="adm-carte" class:erreur={g.tone === 'dgr'}>
        <span class="v-eyebrow">{g.label}</span>
        <strong>{g.percent == null ? '—' : `${g.percent} %`}</strong>
        <span class="adm-jauge {g.tone}" role="progressbar" aria-label={g.label} aria-valuemin="0" aria-valuemax="100" aria-valuenow={g.percent ?? undefined}><span style:width="{g.percent ?? 0}%"></span></span>
        <span class="v-note">{g.detail}</span>
      </div>
    {/each}
  {/if}
</section>

<section class="film-section">
  <div class="film-section-head">
    <h2 class="v-titre">En cours</h2>
    {#if tasks}<span class="v-note">Réencodages en cours : {runningEncodes(tasks.transcodes)}/{tasks.limits.transcodes} · threads : {tasks.limits.threads || 'tous'}</span>{/if}
  </div>
  {#if !tasks}
    <Attente erreur={pannes.tasks} reessayer={load} />
  {:else if !tasks.transcodes.length && !directes.length}
    <EtatVide icone="ok">Rien ne tourne en ce moment.</EtatVide>
  {:else}
    <ul class="adm-list" aria-label="Tâches en cours">
      {#each tasks.transcodes as t (t.id)}
        {@const c = coverage(t)}
        <li class="adm-item adm-tache">
          <span class="grow adm-body">
            <strong class="v-ell">{t.title?.name ?? 'Titre inconnu'}</strong>
            <span class="v-note">Lecture · {transcodeQuality(t)} · {t.viewers.length ? t.viewers.map(personName).join(', ') : 'aucun lecteur'}{t.started_at ? ` · ${ago(t.started_at, now)}` : ''}</span>
            <span class="adm-suivi">
              <span class="adm-jauge" role="progressbar" aria-label={`Transcodage de ${t.title?.name ?? 'titre inconnu'}`} aria-valuemin="0" aria-valuemax="100" aria-valuenow={c ?? undefined}><span style:width="{c ?? 0}%"></span></span>
              <span class="adm-mono">{clock(t.covered)}{t.duration ? ` / ${clock(t.duration)}` : ''}</span>
              <span class="v-note adm-mono">{t.description}</span>
            </span>
          </span>
          <span class="adm-col"><span class="v-lbl">CPU</span><span class="adm-mono">{cpuLabel(t.cpu)}</span></span>
          <span class="adm-col"><span class="v-lbl">Mémoire</span><span class="adm-mono">{octets(t.memory)}</span></span>
          <Bouton variante="contour" compact danger disabled={busy === `t${t.id}`} aria-label={`Arrêter le transcodage de ${t.title?.name ?? 'titre inconnu'}`} onclick={() => void stop(t)}>Arrêter</Bouton>
        </li>
      {/each}
      {#each directes as s (s.id)}
        <li class="adm-item adm-tache">
          <span class="grow adm-body"><strong class="v-ell">{s.title.name}</strong><span class="v-note">Lecture directe, sans transcodage · {personName(s.user)}</span></span>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<section class="film-section">
  <div class="film-section-head">
    <h2 class="v-titre">Utilisateurs</h2>
    {#if users}<span class="v-note">{actifs} actif{actifs > 1 ? 's' : ''} dans les {users.active_minutes} dernières minutes · gardé {users.retention_days} jours</span>{/if}
  </div>
  {#if !users}
    <Attente erreur={pannes.users} reessayer={load} />
  {:else if !users.items.length}
    <EtatVide icone="perso">Personne n’est encore passé par Entracte.</EtatVide>
  {:else}
    <table class="adm-episodes adm-utilisateurs">
      <thead><tr><th scope="col">Personne</th><th scope="col">Dernière activité</th><th scope="col">Lectures</th><th scope="col">Téléch.</th><th scope="col">Requêtes</th></tr></thead>
      <tbody>
        {#each users.items as u (u.sub)}
          <tr>
            <td class="v-ell"><span class="adm-presence" class:actif={u.active} aria-hidden="true"></span><PersonneCompte sub={u.sub} nom={u.name || u.sub} detail />{#if u.streams}{' '}<Etiquette ton="info">{u.streams === 1 ? 'regarde' : `${u.streams} lectures`}</Etiquette>{/if}{#if u.active}{' '}<span class="v-sr">(actif)</span>{/if}</td>
            <td title={date(u.last_seen)}>{ago(u.last_seen, now)}</td>
            <td class="adm-num">{u.playbacks}</td>
            <td class="adm-num">{u.downloads}</td>
            <td class="adm-num">{u.requests}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</section>

<section class="film-section">
  <div class="film-filters">
    <h2 class="v-titre film-filters-title">Historique des téléchargements</h2>
    <label class="film-search"><Icon name="perso" size={16} /><span class="v-sr">Personne</span>
      <select class="plbls-input" bind:value={person}>
        <option value="">Tout le monde</option>
        {#each users?.items ?? [] as u (u.sub)}<option value={u.sub}>{personName(u)}</option>{/each}
      </select>
    </label>
  </div>
  {#if !history.data}
    <Attente erreur={history.erreur} reessayer={history.lire} />
  {:else if !history.data.length}
    <EtatVide icone="ok">Aucun téléchargement.</EtatVide>
  {:else}
    <ul class="adm-list" aria-label="Historique des téléchargements">
      {#each history.data as h (h.id)}
        <li class="adm-item">
          <span class="grow adm-body">
            <strong class="v-ell">{h.title.name}</strong>
            <span class="v-note"><PersonneCompte sub={h.user?.sub} nom={personName(h.user)} /> · {date(h.requested_at)} · {octets(h.size)}</span>
          </span>
        </li>
      {/each}
    </ul>
  {/if}
</section>
