<script lang="ts">
  import { onMount } from 'svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { medias } from '../../lib/medias'
  import Icon from '../../components/Icon.svelte'
  import { fullTitle, nearEnd, pickSubtitle, playPrefs, saveDue, trackName, type FilmTrack } from './films'
  import { horsLigne } from './telechargements.svelte'
  import { lisible, trierTelechargements } from './telechargements'

  let { id, retour = hrefs.films('downloads') }: { id: string; retour?: string } = $props()

  let hote = $state<HTMLElement>()
  let video: HTMLVideoElement | null = null
  let erreur = $state('')
  let position = $state(0)
  let duree = $state(0)

  const t = $derived(horsLigne.de(id))
  const suivant = $derived.by(() => {
    if (!t || t.item.kind !== 'episode' || !t.item.series_id) return null
    const liste = trierTelechargements(horsLigne.liste.filter((x) => x.item.series_id === t.item.series_id && lisible(x, Date.now())))
    return liste[liste.findIndex((x) => x.id === id) + 1] ?? null
  })
  const proposerSuivant = $derived(!!suivant && nearEnd(position, duree))

  let enregistre = 0
  const noter = (forcer = false) => {
    if (!video || !Number.isFinite(video.currentTime) || video.currentTime <= 0 || !horsLigne.de(id)) return
    if (!forcer && !saveDue(enregistre, Date.now())) return
    enregistre = Date.now()
    horsLigne.noterPosition(id, video.currentTime)
    if (navigator.onLine) void horsLigne.synchroniser()
  }

  onMount(() => {
    const urls: string[] = []
    let fini = false
    void (async () => {
      const el = horsLigne.de(id)
      if (!el || !lisible(el, Date.now())) { erreur = 'Ce téléchargement n’est plus lisible : reconnecte-toi pour le renouveler.'; return }
      const src = await horsLigne.source(id)
      if (!src) { erreur = 'Le fichier de ce téléchargement est introuvable sur cet appareil.'; return }
      urls.push(src)
      const v = document.createElement('video')
      v.className = 'film-offline-video'
      v.controls = true
      v.playsInline = true
      v.preload = 'auto'
      const prefs = (() => { try { return playPrefs(localStorage) } catch { return playPrefs(null) } })()
      const gardes: FilmTrack[] = []
      for (const p of el.sousTitres) {
        const u = await horsLigne.sousTitre(id, p.n)
        if (!u) continue
        urls.push(u)
        gardes.push(p)
        const piste = document.createElement('track')
        piste.kind = 'subtitles'
        piste.src = u
        piste.label = trackName(p)
        if (p.language) piste.srclang = p.language
        v.appendChild(piste)
      }
      const choisie = pickSubtitle(gardes, prefs.subtitles)
      if (fini || !hote) { urls.forEach((u) => URL.revokeObjectURL(u)); return }
      v.addEventListener('loadedmetadata', () => {
        duree = v.duration || el.item.duration
        const depart = horsLigne.de(id)?.position ?? 0
        if (depart > 0 && depart < duree - 30) v.currentTime = depart
        for (let i = 0; i < v.textTracks.length; i++) v.textTracks[i].mode = gardes[i]?.n === choisie ? 'showing' : 'disabled'
        void v.play().catch(() => {})
      })
      v.addEventListener('timeupdate', () => { position = v.currentTime; noter() })
      v.addEventListener('play', () => medias.demarre('film'))
      v.addEventListener('pause', () => noter(true))
      v.addEventListener('ended', () => noter(true))
      v.src = src
      video = v
      hote.appendChild(v)
    })()
    return () => {
      fini = true
      noter(true)
      video?.pause()
      video?.removeAttribute('src')
      video?.remove()
      video = null
      urls.forEach((u) => URL.revokeObjectURL(u))
    }
  })
</script>

<div class="film-player film-offline">
  <div class="film-player-top">
    <a class="watch-btn" href={retour} aria-label="Fermer le lecteur"><Icon name="x" size={22} /></a>
    <div class="grow film-player-title"><strong class="truncate">{t ? fullTitle(t.item) : ''}</strong><span class="film-player-sub">Hors ligne</span></div>
  </div>
  <div class="film-player-video">
    {#if erreur}
      <div class="watch-msg plbls-alert plbls-alert--erreur" role="alert"><p class="plbls-alert__corps">{erreur}</p></div>
    {/if}
    <div class="film-offline-hote" bind:this={hote}></div>
    {#if proposerSuivant && suivant}
      <button class="plbls-button film-skip" onclick={() => { noter(true); router.go(hrefs.films('offline', suivant.id)) }}><Icon name="suivant" size={16} /> Épisode suivant</button>
    {/if}
  </div>
</div>

<style>
  .film-offline-hote { width: 100%; height: 100%; }
  .film-offline-hote :global(.film-offline-video) { width: 100%; height: 100%; background: #000; object-fit: contain; }
</style>
