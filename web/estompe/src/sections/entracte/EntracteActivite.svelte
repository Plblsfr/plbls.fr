<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import Loader from '../../components/Loader.svelte'
  import { entracteApi } from '../../lib/api'
  import { confirmer } from '../../lib/confirm.svelte'
  import { notify } from '../../lib/ui'
  import { ago, coverage, cpuLabel, gauges, octets, personName, qualityLabel, transcodeQuality, type ActivityHistoryItem, type ActivityPreparation, type ActivitySystem, type ActivityTasks, type ActivityTranscode, type ActivityUsers } from './activite'
  import { clock } from './films'

  const RAFRAICHIR = 5_000

  let tasks = $state<ActivityTasks | null>(null)
  let system = $state<ActivitySystem | null>(null)
  let users = $state<ActivityUsers | null>(null)
  let history = $state<ActivityHistoryItem[] | null>(null)
  let person = $state('')
  let busy = $state('')
  let now = $state(Date.now())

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
    if (t.status === 'rejected' && !tasks) notify.error(t.reason, 'L’activité est indisponible')
  }
  async function loadHistory() {
    try { history = (await entracteApi.activityHistory(person)).items } catch (e) { history = []; notify.error(e, 'L’historique est indisponible') }
  }
  $effect(() => {
    void load()
    const minuteur = setInterval(() => { if (!document.hidden) void load() }, RAFRAICHIR)
    return () => clearInterval(minuteur)
  })
  $effect(() => { person; void loadHistory() })

  async function stop(t: ActivityTranscode) {
    const quoi = t.title?.name ?? 'ce transcodage'
    const qui = t.viewers.length ? ` La lecture de ${t.viewers.map(personName).join(', ')} s’arrête.` : ''
    if (!(await confirmer({ titre: `Arrêter le transcodage de « ${quoi} »`, message: `ffmpeg est arrêté et ses segments supprimés.${qui}`, action: 'Arrêter', destructif: true }))) return
    busy = `t${t.id}`
    try { await entracteApi.activityStopTranscode(t.id); notify.ok('Transcodage arrêté.') } catch (e) { notify.error(e, 'Le transcodage n’a pas pu être arrêté') } finally { busy = ''; await load() }
  }

  async function cancel(p: ActivityPreparation) {
    if (!(await confirmer({ titre: `Annuler la préparation de « ${p.title.name} »`, message: `${personName(p.user)} verra le téléchargement en échec et pourra le relancer.`, action: 'Annuler la préparation', destructif: true }))) return
    busy = p.id
    try { await entracteApi.activityCancelPreparation(p.id); notify.ok('Préparation annulée.') } catch (e) { notify.error(e, 'La préparation n’a pas pu être annulée') } finally { busy = ''; await load(); await loadHistory() }
  }
</script>

<section class="adm-etat" aria-label="Charge du serveur">
  {#if !system}
    <Loader />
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
    {#if tasks}<span class="v-note">Transcodages : {tasks.transcodes.length}/{tasks.limits.transcodes} · préparations simultanées : {tasks.limits.preparations} · threads : {tasks.limits.threads || 'tous'}</span>{/if}
  </div>
  {#if !tasks}
    <Loader />
  {:else if !tasks.transcodes.length && !tasks.preparations.length && !directes.length}
    <div class="v-empty"><Icon name="ok" size={28} /><p class="v-note">Rien ne tourne en ce moment.</p></div>
  {:else}
    <ul class="adm-list" aria-label="Tâches en cours">
      {#each tasks.transcodes as t (t.id)}
        {@const c = coverage(t)}
        <li class="adm-item adm-tache">
          <span class="grow adm-body">
            <strong class="truncate">{t.title?.name ?? 'Titre inconnu'}</strong>
            <span class="v-note">Lecture · {transcodeQuality(t)} · {t.viewers.length ? t.viewers.map(personName).join(', ') : 'aucun lecteur'}{t.started_at ? ` · ${ago(t.started_at, now)}` : ''}</span>
            <span class="adm-suivi">
              <span class="adm-jauge" role="progressbar" aria-label={`Transcodage de ${t.title?.name ?? 'titre inconnu'}`} aria-valuemin="0" aria-valuemax="100" aria-valuenow={c ?? undefined}><span style:width="{c ?? 0}%"></span></span>
              <span class="adm-mono">{clock(t.covered)}{t.duration ? ` / ${clock(t.duration)}` : ''}</span>
              <span class="v-note adm-mono">{t.description}</span>
            </span>
          </span>
          <span class="adm-col"><span class="v-lbl">CPU</span><span class="adm-mono">{cpuLabel(t.cpu)}</span></span>
          <span class="adm-col"><span class="v-lbl">Mémoire</span><span class="adm-mono">{octets(t.memory)}</span></span>
          <button class="plbls-button plbls-button--compact plbls-button--contour plbls-button--danger" disabled={busy === `t${t.id}`} aria-label={`Arrêter le transcodage de ${t.title?.name ?? 'titre inconnu'}`} onclick={() => void stop(t)}>Arrêter</button>
        </li>
      {/each}
      {#each tasks.preparations as p (p.id)}
        {@const pct = Math.round(p.progress * 100)}
        <li class="adm-item adm-tache">
          <span class="grow adm-body">
            <strong class="truncate">{p.title.name}</strong>
            <span class="v-note">Téléchargement · {qualityLabel(p.quality, p.copy)} · {personName(p.user)} · demandé {ago(p.requested_at, now)}</span>
            {#if p.state === 'en_cours'}
              <span class="adm-suivi"><span class="adm-jauge" role="progressbar" aria-label={`Préparation de ${p.title.name}`} aria-valuemin="0" aria-valuemax="100" aria-valuenow={pct}><span style:width="{pct}%"></span></span><span class="adm-mono">{pct} %</span></span>
            {/if}
          </span>
          {#if p.state === 'en_cours'}
            <span class="adm-col"><span class="v-lbl">CPU</span><span class="adm-mono">{cpuLabel(p.cpu)}</span></span>
            <span class="adm-col"><span class="v-lbl">Mémoire</span><span class="adm-mono">{octets(p.memory)}</span></span>
          {:else}
            <span class="v-tag">En file</span>
          {/if}
          <button class="plbls-button plbls-button--compact plbls-button--contour plbls-button--danger" disabled={busy === p.id} aria-label={`Annuler la préparation de ${p.title.name}`} onclick={() => void cancel(p)}>Annuler</button>
        </li>
      {/each}
      {#each directes as s (s.id)}
        <li class="adm-item adm-tache">
          <span class="grow adm-body"><strong class="truncate">{s.title.name}</strong><span class="v-note">Lecture directe, sans transcodage · {personName(s.user)}</span></span>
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
    <Loader />
  {:else if !users.items.length}
    <div class="v-empty"><Icon name="perso" size={28} /><p class="v-note">Personne n’est encore passé par Entracte.</p></div>
  {:else}
    <table class="adm-episodes adm-utilisateurs">
      <thead><tr><th scope="col">Personne</th><th scope="col">Dernière activité</th><th scope="col">Lectures</th><th scope="col">Téléch.</th><th scope="col">Requêtes</th></tr></thead>
      <tbody>
        {#each users.items as u (u.sub)}
          <tr>
            <td class="truncate"><span class="adm-presence" class:actif={u.active} aria-hidden="true"></span>{u.name || u.sub}{#if u.streams}{' '}<span class="v-tag info">{u.streams === 1 ? 'regarde' : `${u.streams} lectures`}</span>{/if}{#if u.active}{' '}<span class="v-sr">(actif)</span>{/if}</td>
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
        {#each users?.items ?? [] as u (u.sub)}<option value={u.sub}>{u.name || u.sub}</option>{/each}
      </select>
    </label>
  </div>
  {#if !history}
    <Loader />
  {:else if !history.length}
    <div class="v-empty"><Icon name="ok" size={28} /><p class="v-note">Aucun téléchargement terminé.</p></div>
  {:else}
    <ul class="adm-list" aria-label="Historique des téléchargements">
      {#each history as h (h.id)}
        <li class="adm-item">
          <span class="grow adm-body">
            <strong class="truncate">{h.title.name}</strong>
            <span class="v-note">{qualityLabel(h.quality, h.copy)} · {personName(h.user)} · {date(h.requested_at)}{h.size ? ` · ${octets(h.size)}` : ''}</span>
            {#if h.error}<span class="v-note adm-err" role="alert"><Icon name="alerte" size={14} /> {h.error}</span>{/if}
          </span>
          <span class="v-tag {h.state === 'pret' ? 'ok' : 'dgr'}">{h.state === 'pret' ? 'Prêt' : 'Échec'}</span>
        </li>
      {/each}
    </ul>
  {/if}
</section>
