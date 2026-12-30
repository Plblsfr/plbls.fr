<script lang="ts">
  import { Icon, BoutonIcone, Bouton, Interrupteur } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { api, requestAt } from '../../lib/api'
  import { app } from '../../lib/store.svelte'
  import { platform } from '../../../../socle/lib/platform'
  import { notify } from '../../../../socle/lib/ui'
  import { WatchPlayer, watchView } from './watch.svelte'
  import { lastAction, titreVideo, waitingText } from './watch'
  import VoiceControls from '../vocal/VoiceControls.svelte'
  import Avatar from '../../components/Avatar.svelte'
  import Lecteur from '../../../../socle/components/Lecteur.svelte'
  import { lectureApi } from '../../../../socle/lecture/api'
  import { serviceInscrit } from '../../../../socle/registre'
  import { PROVIDER_LABEL } from '../../../../socle/lecture/providers'
  import { atCredits, BUFFER_PREFS, inIntro, playPrefs, savePlayPrefs, QUALITY_LABEL, trackName, type BufferPref, type Quality } from '../../../../socle/lecture/films'
  import { hrefs } from '../../../../socle/lib/route.svelte'
  import type { SessionKind, WatchItem } from '../../lib/types'

  let { channelId, people, kind = 'watch', theater = false, ontheater }: { channelId: string; people: { user_id: string; pseudo: string }[]; kind?: SessionKind; theater?: boolean; ontheater?: () => void } = $props()

  const cur = $derived(app[kind][channelId])
  const s = $derived(cur?.state)
  const canDrive = $derived(!!s && (!s.host_only || s.host === app.meId))
  const isHost = $derived(s?.host === app.meId)
  const action = $derived(s ? lastAction({ ...s, by: app.nomDuPseudo(`c:${channelId}`, s.by) }) : '')
  const nomDe = (pseudo: string) => app.nomDuPseudo(`c:${channelId}`, pseudo)
  const ajout = $derived(s?.provider === 'film' ? 'ajouté' : 'ajoutée')
  const waiting = $derived(waitingText(s?.waiting, app.meId ?? '', people))
  const fail = (e: unknown) => notify.error(e, 'Action impossible')

  let host = $state<HTMLElement>()
  let player = $state<WatchPlayer>()
  let link = $state('')
  const store = () => { try { return localStorage } catch { return null } }
  const lecture = playPrefs(store())
  let vol = $state(lecture.volume)
  let muted = $state(lecture.muted)
  let buffer = $state<BufferPref>(lecture.buffer)
  let wifiOnly = $state(lecture.wifiOnly)
  const reseauConnu = (platform.network?.kind() ?? 'unknown') !== 'unknown'
  const RATES = [0.5, 0.75, 1, 1.25, 1.5, 2]

  onMount(() => {
    const p = new WatchPlayer(host!.appendChild(document.createElement('div')), channelId, kind)
    player = p
    watchView.player = p
    void p.start()
    return () => { p.destroy(); watchView.player = null }
  })
  $effect(() => { if (s) { s.rev; s.video; player?.apply() } })
  $effect(() => { s?.provider; s?.video; player?.setVolume(muted ? 0 : vol) })
  const stop = () => {
    if (s?.provider === 'film' && player && atCredits(player.position, player.duration, player.tracks?.outro)) void lectureApi.outroSkipped(s.video).catch(() => {})
    void api.watchAction(channelId, 'ended', { rev: s!.rev }, kind).catch(fail)
  }
  const toggle = () => player?.command({ action: s!.playing ? 'pause' : 'play', position: player.position })
  const intro = $derived(s?.provider === 'film' ? (player?.tracks?.intro ?? null) : null)
  const skippable = $derived(!!player && canDrive && !player.error && !player.loading && inIntro(player.position, intro))
  const skip = () => {
    if (!s || !intro || !skippable) return
    const titre = s.video
    player?.command({ action: 'seek', position: intro.fin })
    void requestAt<void>(lectureApi.base, 'POST', `/titles/${encodeURIComponent(titre)}/intro-skipped`).catch(() => {})
  }
  const nextDue = $derived(!!player && !!s && s.provider === 'film' && canDrive && s.queue.length > 0 && !player.error && atCredits(player.position, player.duration, player.tracks?.outro))

  async function add(e: Event) {
    e.preventDefault()
    const v = link.trim()
    if (!v) return
    try { await api.watchEnqueue(channelId, v, kind); link = '' } catch (err) { fail(err) }
  }
  function move(i: number, d: number) {
    const ids = s!.queue.map((q) => q.id)
    ;[ids[i], ids[i + d]] = [ids[i + d], ids[i]]
    void api.watchReorder(channelId, ids, kind).catch(fail)
  }
</script>

{#snippet hautCinema()}
  <button class="watch-chip" onclick={ontheater}><Icon name="reduire" size={18} /> Réduire</button>
  <span class="watch-faces">{#each people as p (p.user_id)}<Avatar pseudo={p.pseudo} userId={p.user_id} size="sm" />{/each}</span>
  {#if s?.queue.length}<span class="watch-chip">{s.queue.length} à suivre</span>{/if}
{/snippet}
{#snippet titreCinema()}
  <strong class="v-ell">{s ? titreVideo(s) : ''}</strong><span class="watch-by">{ajout} par {s && nomDe(s.by)}</span>
{/snippet}
{#snippet vignette(v: Pick<WatchItem, 'provider' | 'video'>)}
  {#if v.provider === 'youtube'}<img src="https://img.youtube.com/vi/{v.video}/default.jpg" alt="" loading="lazy" referrerpolicy="no-referrer" onerror={(e) => { (e.currentTarget as HTMLElement).style.visibility = 'hidden' }} />{:else}<span class="watch-vignette"><Icon name={v.provider === 'film' ? 'film' : v.provider.startsWith('twitch') ? 'tele' : 'lecture'} size={16} /></span>{/if}
{/snippet}
{#snippet vocal()}<VoiceControls />{/snippet}
{#snippet calques()}
  {#if s && player?.error}
    <div class="lecteur-msg plbls-alert plbls-alert--erreur" role="alert">
      <p class="plbls-alert__corps">{player.error}</p>
      <Bouton compact onclick={() => player?.reload()}>Recharger</Bouton>
      {#if s.queue.length || canDrive}<Bouton compact onclick={stop}>Passer à la suivante</Bouton>{/if}
    </div>
  {:else if player?.slow}
    <div class="lecteur-msg plbls-alert" role="alert">
      <p class="plbls-alert__corps">La vidéo ne se charge pas.</p>
      <Bouton compact onclick={() => player?.reload()}><Icon name="lecture" size={16} /> Recharger</Bouton>
    </div>
  {:else if player?.blocked}
    <button class="lecteur-msg plbls-button v-rose" onclick={() => player?.resume()}><Icon name="lecture" size={18} /> Lancer la lecture</button>
  {:else if waiting}
    <div class="lecteur-msg watch-wait plbls-alert" role="status"><span class="plbls-spinner plbls-spinner--sm" aria-hidden="true"></span><p class="plbls-alert__corps">{waiting}{canDrive ? ' Appuie sur lecture pour reprendre sans attendre.' : ''}</p></div>
  {/if}
  {#if skippable}
    <Bouton class="lecteur-saut" onclick={skip} title="S" aria-keyshortcuts="S"><Icon name="suivant" size={16} /> Passer l’intro</Bouton>
  {:else if nextDue && s}
    <Bouton class="lecteur-saut" onclick={stop} title={s.queue[0]?.meta?.title}><Icon name="suivant" size={16} /> Épisode suivant</Bouton>
  {/if}
{/snippet}
{#snippet options()}
  {#if player?.tracks}
    {@const tracks = player.tracks}
    {#if tracks.audio.length > 1}
      <select class="lecteur-choix" value={tracks.audioN} onchange={(e) => player?.setAudio(Number(e.currentTarget.value))} aria-label="Piste audio">
        {#each tracks.audio as a (a.n)}<option value={a.n}>{trackName(a)}</option>{/each}
      </select>
    {/if}
    {#if tracks.subtitles.length}
      <select class="lecteur-choix" value={tracks.subN ?? -1} onchange={(e) => { const n = Number(e.currentTarget.value); player?.setSubtitle(n < 0 ? null : n) }} aria-label="Sous-titres">
        <option value={-1}>Sans sous-titres</option>
        {#each tracks.subtitles as t (t.n)}<option value={t.n}>{trackName(t)}</option>{/each}
      </select>
    {/if}
    {#if tracks.qualities && tracks.qualities.length > 1}
      <select class="lecteur-choix" value={tracks.quality} onchange={(e) => player?.setQuality(e.currentTarget.value as Quality)} aria-label="Qualité">
        {#each tracks.qualities as q (q)}<option value={q}>{QUALITY_LABEL[q]}</option>{/each}
      </select>
    {/if}
    <select class="lecteur-choix" value={buffer} onchange={(e) => { buffer = e.currentTarget.value as BufferPref; player?.setBuffer(buffer) }} aria-label="Chargement" title="Combien de film charger d’avance, sur cet appareil">
      {#each BUFFER_PREFS as [v, nom] (v)}<option value={v}>Chargement : {nom}</option>{/each}
    </select>
    {#if reseauConnu}
      <Interrupteur class="lecteur-case" title="Hors Wi-Fi, le chargement d’avance reste normal" checked={wifiOnly} onchange={(v) => { wifiOnly = v; player?.setWifiOnly(v) }}>Wi-Fi seulement</Interrupteur>
    {/if}
  {/if}
  {#if player && player.captions !== null}
    <select class="lecteur-choix" value={player.captions ? 'on' : 'off'} onchange={(e) => player?.setCaptions(e.currentTarget.value === 'on')} aria-label="Sous-titres" title="Sous-titres sur cet appareil">
      <option value="off">Sans sous-titres</option>
      <option value="on">Avec sous-titres</option>
    </select>
  {/if}
  {#if s}
    <select class="lecteur-choix" disabled={!canDrive} value={s.rate} onchange={(e) => player?.command({ action: 'rate', rate: Number(e.currentTarget.value) })} aria-label="Vitesse">
      {#each RATES as r (r)}<option value={r}>×{r}</option>{/each}
    </select>
  {/if}
{/snippet}
{#if s}
  {@const live = s.provider === 'twitch_live' || s.provider === 'twitch_clip'}
  {@const queued = s.queue.length}
  <section class="watch" aria-label={kind === 'cinema' ? 'Cinéma' : 'Regarder ensemble'}>
    <div class="watch-main">
      <div class="watch-head row">
        <span class="watch-pill" class:att={player?.suspended} aria-live="polite"><Icon name={player?.suspended ? 'alerte' : 'ok'} size={14} />{player?.suspended ? 'Trop de changements d’un coup : la vidéo se recale dans quelques secondes.' : action || 'Tout le monde voit la même chose'}</span>
        <span class="grow"></span>
        {#if isHost && s.provider !== 'film'}
          <Interrupteur class="watch-host" checked={s.host_only} onchange={(v) => void api.watchHostOnly(channelId, v, kind).catch(fail)}>Seul l'hôte pilote</Interrupteur>
        {:else if s.host_only}<span class="v-tag"><Icon name="cadenas" size={12} /> Seul l'hôte pilote</span>{/if}
        {#if canDrive && queued}<Bouton variante="contour" compact onclick={stop}><Icon name="suivant" size={14} /> {s.provider === 'film' ? 'Épisode suivant' : 'Suivante'}</Bouton>{/if}
        {#if player}<Bouton variante="contour" compact onclick={() => player?.reload()} title="Recharger la vidéo chez moi seulement">Recharger</Bouton>{/if}
        {#if canDrive}<Bouton variante="contour" compact onclick={() => void api.watchStop(channelId, kind).catch(fail)}>Arrêter</Bouton>{/if}
      </div>
      <Lecteur classe="watch-player" label={kind === 'cinema' ? 'Lecteur du cinéma' : 'Lecteur partagé'} lecture={s.playing} position={player?.position ?? 0} duree={player?.duration ?? 0} tampon={player?.buffered ?? []}
        bind:volume={vol} bind:muet={muted} onson={(v, m) => savePlayPrefs(store(), { volume: v, muted: m })} ontoggle={toggle} onseek={(p) => player?.command({ action: 'seek', position: p })} onsaut={skip} sautable={skippable} globaux={['skip']}
        pilotable={canDrive} commandes={!!player && !live} pleinEcran={false}
        centre={!player || player.error || player.slow || player.blocked || live ? null : !s.playing && canDrive ? 'lecture' : player.loading ? 'chargement' : null}
        haut={theater ? hautCinema : undefined} titre={theater ? titreCinema : undefined} fin={theater ? vocal : undefined} {calques} {options}>
        <div class="watch-video" bind:this={host}></div>
      </Lecteur>
      <div class="watch-title row">
        <div class="grow">
          <h2>{titreVideo(s)}</h2>
          <p class="v-note">{s.meta?.title ? `${PROVIDER_LABEL[s.provider] ?? 'Vidéo'} · ` : ''}{ajout} par {nomDe(s.by)}</p>
        </div>
        {#if ontheater}<Bouton variante="contour" onclick={ontheater}><Icon name="agrandir" size={18} /> Agrandir</Bouton>{/if}
      </div>
    </div>
    <aside class="watch-side" aria-label="Participants et file d'attente">
      <section class="watch-card">
      <h3 class="watch-h">Dans le salon <span class="watch-count">{people.length}</span></h3>
      <ul class="watch-people" aria-label="Participants">
        {#each people as p (p.user_id)}
          <li class:loading={s.ready[p.user_id] === false}><Avatar pseudo={p.pseudo} userId={p.user_id} size="sm" /><span class="grow v-ell">{p.pseudo}{s.host === p.user_id ? ' (hôte)' : ''}</span><span class="v-tag" class:ok={!!s.ready[p.user_id]} class:att={s.ready[p.user_id] === false}>{s.ready[p.user_id] === false ? 'chargement' : s.ready[p.user_id] ? 'prêt' : 'attente'}</span></li>
        {/each}
      </ul>
      </section>
      <section class="watch-card">
      <h3 class="watch-h">File d'attente <span class="watch-count v-mono">{queued} / 10</span></h3>
      {#if kind === 'cinema'}
        {#if canDrive}<a class="plbls-button plbls-button--compact plbls-button--contour" href={serviceInscrit('films')?.adresse}><Icon name="film" size={16} /> Changer de titre</a>{/if}
      {:else}
      <form class="watch-add" onsubmit={add}>
        <input class="watch-link" bind:value={link} placeholder="Lien d'une autre vidéo" aria-label="Lien de la vidéo à ajouter à la file" maxlength="2000" />
        <button class="lecteur-btn watch-go" disabled={!link.trim()} aria-label="Ajouter"><Icon name="plus" size={18} /></button>
      </form>
      {/if}
      <ol class="watch-queue">
        <li class="row now">
{@render vignette(s)}<span class="watch-qt grow"><strong class="v-ell" title={titreVideo(s)}>{titreVideo(s)}</strong><span class="v-ell">En lecture</span></span>
        </li>
        {#each s.queue as q, i (q.id)}
          <li class="row">
            {@render vignette(q)}
            <span class="watch-qt grow"><strong class="v-ell" title={titreVideo(q)}>{titreVideo(q)}</strong><span class="v-ell">{q.provider === 'film' ? 'ajouté' : 'ajoutée'} par {nomDe(q.by)}</span></span>
            {#if canDrive}
              <BoutonIcone icone="envoi" label="Monter" taille="sm" tailleIcone={14} disabled={i === 0} onclick={() => move(i, -1)} />
              <BoutonIcone icone="bas" label="Descendre" taille="sm" tailleIcone={14} disabled={i === s.queue.length - 1} onclick={() => move(i, 1)} />
            {/if}
            {#if canDrive || q.by_id === app.meId}<BoutonIcone icone="x" label="Retirer de la file" taille="sm" tailleIcone={14} onclick={() => void api.watchDequeue(channelId, q.id, kind).catch(fail)} />{/if}
          </li>
        {/each}
      </ol>
      </section>
    </aside>
  </section>
{/if}
