<script lang="ts">
  import { Icon, menuFrom, type MenuItem } from '@plbls/ui-svelte'
  import { voice, SHORTCUT } from './voice.svelte'
  import { app } from '../../lib/store.svelte'
  import { prefs } from '../../../../socle/lib/prefs.svelte'
  import { platform } from '../../../../socle/lib/platform'
  import { touchesLisibles } from '../../../../socle/lib/touches'
  import { openSettings } from '../../../../socle/lib/settings.svelte'
  import { hrefs, router } from '../../../../socle/lib/route.svelte'
  import Quality from '../../components/Quality.svelte'
  import { soundboard } from '../soundboard/soundboard.svelte'

  let { panel = false }: { panel?: boolean } = $props()

  const where = $derived(voice.channelId ? app.channel(voice.channelId) : null)
  const allowed = (p: 'speak' | 'video' | 'share_screen') => !where || app.can(where.server.id, p, where.channel.id)
  const canShare = typeof navigator !== 'undefined' && !!navigator.mediaDevices?.getDisplayMedia && allowed('share_screen')
  const pct = (db: number) => Math.min(100, Math.max(0, ((db + 80) / 80) * 100)) // jauge de -80 à 0 dBFS
  const mic = $derived(voice.muted ? 'Réactiver le micro' : 'Couper le micro')
  const ear = $derived(voice.deafened ? 'Réactiver le son' : 'Couper le son')
  const cam = $derived(voice.camera ? 'Couper la caméra' : 'Activer la caméra')
  const tip = (label: string, key?: string) => (key ? `${label} (${key})` : label)
  const me = $derived(voice.quality[app.meId])
  // parle alors que le micro est coupé : le signal du micro dépasse le seuil de voix
  const mutedTalking = $derived(voice.muted && !voice.deafened && voice.level > prefs.vadThreshold)

  async function devices(from: Element, kind: 'audioinput' | 'audiooutput') {
    const list = (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === kind)
    const cur = kind === 'audioinput' ? prefs.micId : prefs.speakerId
    const items: MenuItem[] = [{ label: 'Par défaut', checked: !cur, run: () => choose(kind, '') }]
    list.filter((d) => d.deviceId !== 'default').forEach((d, i) => items.push({ label: d.label || (kind === 'audioinput' ? `Micro ${i + 1}` : `Sortie ${i + 1}`), checked: d.deviceId === cur, run: () => choose(kind, d.deviceId) }))
    items.push({ label: kind === 'audioinput' ? 'Réglages du micro…' : 'Réglages du son…', sep: true, run: () => openSettings('voice') })
    menuFrom(from, items, true)
  }
  function choose(kind: 'audioinput' | 'audiooutput', id: string) {
    if (kind === 'audioinput') prefs.micId = id
    else prefs.speakerId = id
    prefs.save()
    void voice.switchDevice(kind)
  }
  const appel = platform.voiceCall
  const SORTIES = { 'haut-parleur': { label: 'Haut-parleur', icone: 'volume' }, ecouteur: { label: 'Écouteur du téléphone', icone: 'phone' }, casque: { label: 'Casque ou Bluetooth', icone: 'headphones' } } as const
  function sorties(from: Element) {
    menuFrom(from, (appel?.sorties?.() ?? []).map((s) => ({ ...SORTIES[s.id], checked: s.active, run: () => appel?.choisirSortie?.(s.id) })), true)
  }
  const overlay = platform.voiceOverlay
  const ov = $derived(overlay?.hidden() ? 'Afficher les voix par-dessus les jeux' : 'Masquer les voix par-dessus les jeux')
  const scr = $derived(voice.screen ? 'Arrêter le partage' : "Partager l'écran")
  const showOverlay = !!overlay?.available()
  const tactile = typeof matchMedia === 'function' && matchMedia('(pointer: coarse)').matches
  let w = $state(0)
  let fenetre = $state(0)
  const doigt = $derived(tactile || (!panel && fenetre > 0 && fenetre <= 480))
  const PAS = 48
  const places = $derived.by(() => {
    if (!doigt) return !panel || !w || w >= 304 ? 3 : w >= 264 ? 2 : w >= 224 ? 1 : 0
    const largeur = panel ? w : Math.min(fenetre - 60, 640)
    return Math.max(0, Math.floor((largeur + 4) / PAS) - (allowed('speak') ? 4 : 3) - (appel?.sorties ? 1 : 0))
  })
  const silent = $derived(prefs.vad && !prefs.ptt && !voice.muted && !voice.voiceActive)
  const canSounds = $derived(!!where && app.on('soundboard') && allowed('speak'))
  const sonsLabel = $derived(prefs.soundboardsCoupes ? 'Sons (soundboards coupés)' : 'Sons')
  const visibles = $derived([allowed('video') && 'camera', canShare && 'ecran', canSounds && 'sons'].filter(Boolean).slice(0, places))
  const showCam = $derived(visibles.includes('camera'))
  const showShare = $derived(visibles.includes('ecran'))
  const showSounds = $derived(visibles.includes('sons'))
  const suite = $derived(doigt || (canShare && voice.screen) || showOverlay || (allowed('video') && !showCam) || (canShare && !showShare) || (canSounds && !showSounds))

  function sounds(from: Element) {
    const cid = voice.channelId
    if (!where || !cid) return
    const list = soundboard.duServeur(where.server.id)
    const sons: MenuItem[] = list.length ? list.map((s, i) => ({ label: s.name, sep: !i, run: () => void soundboard.jouer(cid, s.id) })) : app.can(where.server.id, 'manage_server')
      ? [{ label: 'Ajouter des sons…', icone: 'plus', sep: true, aide: 'Des sons courts que tout le salon entend', run: () => router.go(hrefs.reglagesServeur(where.server.id, 'sounds')) }]
      : [{ label: 'Aucun son dans ce serveur', aide: 'Demande à la personne qui le gère d’en ajouter', inactif: true, sep: true, run: () => {} }]
    const coupes = prefs.soundboardsCoupes
    const items: MenuItem[] = [{ label: coupes ? 'Réactiver les soundboards' : 'Couper les soundboards', icone: coupes ? 'volume' : 'volcoupe', aide: 'Pour toi seulement, les voix restent', run: () => soundboard.couper(!coupes) }, ...sons]
    menuFrom(from, items, true)
  }

  function more(e: MouseEvent) {
    const from = e.currentTarget as Element
    const items: MenuItem[] = []
    if (!showCam && allowed('video')) items.push({ label: cam, icone: 'camera', run: () => voice.requestCamera(), checked: voice.camera })
    if (!showShare && canShare) items.push({ label: scr, icone: 'ecran', run: () => voice.requestScreen(), checked: voice.screen })
    if (!showSounds && canSounds) items.push({ label: 'Sons…', icone: 'onde', run: () => sounds(from) })
    if (canShare && voice.screen) items.push({ label: 'Qualité du partage…', icone: 'curseurs', run: () => (voice.picker = 'screen') })
    if (doigt && allowed('speak')) items.push({ label: 'Choisir le micro…', icone: 'mic', sep: items.length > 0, run: () => void devices(from, 'audioinput') })
    if (doigt && !appel?.sorties) items.push({ label: 'Choisir la sortie audio…', icone: 'casque', run: () => void devices(from, 'audiooutput') })
    if (showOverlay) items.push({ label: ov, icone: 'oeil', run: overlay!.toggle, checked: overlay!.hidden() })
    menuFrom(from, items, true)
  }
</script>

<svelte:window bind:innerWidth={fenetre} />

<div class="vctl" class:vctl--doigt={doigt} bind:clientWidth={w} role="group" aria-label="Commandes vocales">
  {#if !panel && !doigt && me && me !== 'unknown'}<span class="vquality"><Quality q={me} ms={voice.latence} /></span><span class="vsep" aria-hidden="true"></span>{/if}
  {#if allowed('speak')}
    <span class="vsplit">
      <button class="vbtn" class:off={voice.muted} class:silent aria-pressed={voice.muted} onclick={() => voice.toggleMute()} aria-label={mic} title={tip(mic, SHORTCUT.mute)}><Icon name={voice.muted ? 'mic-off' : 'mic'} size={20} />{#if !voice.muted}<span class="vlevel" aria-hidden="true" style:width="{pct(voice.level)}%" class:over={voice.level > prefs.vadThreshold}></span>{/if}</button>
      {#if !doigt}<button class="vcaret" onclick={(e) => void devices(e.currentTarget, 'audioinput')} aria-haspopup="menu" aria-label="Choisir le micro" title="Choisir le micro"><Icon name="chevron" size={12} /></button>{/if}
    </span>
  {/if}
  <span class="vsplit">
    <button class="vbtn" class:off={voice.deafened} aria-pressed={voice.deafened} onclick={() => voice.toggleDeafen()} aria-label={ear} title={tip(ear, SHORTCUT.deafen)}><Icon name={voice.deafened ? 'headphones-off' : 'headphones'} size={20} /></button>
    {#if !doigt}<button class="vcaret" onclick={(e) => void devices(e.currentTarget, 'audiooutput')} aria-haspopup="menu" aria-label="Choisir la sortie audio" title="Choisir la sortie audio"><Icon name="chevron" size={12} /></button>{/if}
  </span>
  {#if doigt && appel?.sorties}<button class="vbtn" onclick={(e) => sorties(e.currentTarget)} aria-haspopup="menu" aria-label="Haut-parleur ou écouteur" title="Haut-parleur ou écouteur"><Icon name="volume" size={20} /></button>{/if}
  {#if showCam}<button class="vbtn" class:on={voice.camera} aria-pressed={voice.camera} onclick={() => voice.requestCamera()} aria-label={cam} title={tip(cam, SHORTCUT.camera)}><Icon name={voice.camera ? 'camera' : 'camera-off'} size={20} /></button>{/if}
  {#if showShare}
    <button class="vbtn" class:on={voice.screen} aria-pressed={voice.screen} onclick={() => voice.requestScreen()} aria-label={scr} title={tip(scr, SHORTCUT.screen)}><Icon name="monitor" size={20} /></button>
  {/if}
  {#if showSounds}<button class="vbtn" class:off={prefs.soundboardsCoupes} onclick={(e) => sounds(e.currentTarget)} aria-haspopup="menu" aria-label={sonsLabel} title={sonsLabel}><Icon name="onde" size={20} /></button>{/if}
  {#if panel || doigt}
    {#if suite}
      <button class="vbtn" onclick={more} aria-haspopup="menu" aria-label="Plus d'options" title="Plus d'options"><Icon name="more" size={20} /></button>
    {/if}
  {:else}
    {#if canShare && voice.screen}
      <button class="vbtn" onclick={() => (voice.picker = 'screen')} aria-label="Qualité du partage" title="Qualité du partage"><Icon name="sliders" size={20} /></button>
    {/if}
    {#if showOverlay}
      <button class="vbtn" class:off={overlay!.hidden()} aria-pressed={overlay!.hidden()} onclick={overlay!.toggle} aria-label={ov} title={ov}><Icon name="eye" size={20} /></button>
    {/if}
  {/if}
  <span class="vsep vend" aria-hidden="true"></span>
  <button class="vbtn leave" onclick={() => voice.leave()} aria-label="Quitter le vocal" title="Quitter le vocal"><Icon name="phone-off" size={20} /></button>
</div>

{#if mutedTalking}<p class="small vwarn" role="status">Ton micro est coupé</p>{/if}

{#if panel && prefs.ptt}
  <p class="small v-mute vptt">Parler en appuyant : maintiens <kbd>{touchesLisibles(prefs.pttKey)}</kbd>{voice.talking ? ' · tu parles' : ''}</p>
  {#if platform.globalPtt?.refus(prefs.pttKey)}<p class="small vwarn" role="status">{platform.globalPtt.refus(prefs.pttKey)}</p>{/if}
{/if}
