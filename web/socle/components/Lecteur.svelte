<script lang="ts">
  import { Icon, surcoucheOuverte } from '@plbls/ui-svelte'
  import { untrack, type Snippet } from 'svelte'
  import { basculeSon, borne, CHARGEMENT_MS, clock, IDLE_MS, pas, SEEK_STEP, seekTrack, shortcut, VOLUME_STEP, type Range, type Shortcut } from '../lib/lecteur'

  type Centre = 'lecture' | 'chargement' | null

  let {
    lecture, position, duree, tampon = [], volume = $bindable(100), muet = $bindable(false),
    ontoggle, onseek, onson, onsaut, sautable = false,
    pilotable = true, commandes = true, compact = false, sauts = false, pleinEcran = true,
    raccourcis = true, globaux = [], garder = false, centre, label = 'Lecteur vidéo', classe = '',
    children, haut, calques, titre, options, fin,
  }: {
    lecture: boolean
    position: number
    duree: number
    tampon?: Range[]
    volume?: number
    muet?: boolean
    ontoggle: () => void
    onseek: (s: number) => void
    onson?: (volume: number, muet: boolean) => void
    onsaut?: () => void
    sautable?: boolean
    pilotable?: boolean
    commandes?: boolean
    compact?: boolean
    sauts?: boolean
    pleinEcran?: boolean
    raccourcis?: boolean
    globaux?: readonly Shortcut[]
    garder?: boolean
    centre?: Centre
    label?: string
    classe?: string
    children: Snippet
    haut?: Snippet
    calques?: Snippet
    titre?: Snippet
    options?: Snippet
    fin?: Snippet
  } = $props()

  let racine = $state<HTMLElement>()
  let barre = $state<HTMLElement>()
  let hauteurBarre = $state(0)
  let drag = $state<number | null>(null)
  let idle = $state(false)
  let discret = $state(false)
  let minuterie: ReturnType<typeof setTimeout> | undefined
  let verrou = $state(false)
  let cadenas = $state(false)

  const d = $derived(Number.isFinite(duree) && duree > 0 ? duree : 0)
  const affiche = $derived(drag ?? position)
  const voulu = $derived<Centre>(centre !== undefined ? centre : !lecture && pilotable && commandes ? 'lecture' : null)
  const milieu = $derived<Centre>(discret && voulu === 'lecture' ? 'chargement' : voulu)
  const pct = (v: number, max: number) => `${max ? Math.min(100, (v / max) * 100) : 0}%`

  const aller = (s: number) => { if (pilotable) onseek(borne(s, d)) }
  const regler = (v: { volume: number; muet: boolean }) => { volume = v.volume; muet = v.muet; onson?.(v.volume, v.muet) }
  type VideoIos = HTMLVideoElement & { webkitEnterFullscreen?: () => void }
  const pleinPossible = 'requestFullscreen' in Element.prototype || 'webkitEnterFullscreen' in HTMLVideoElement.prototype
  const basculerPlein = () => {
    if (document.fullscreenElement) return void document.exitFullscreen()
    if (racine?.requestFullscreen) return void racine.requestFullscreen().catch(() => {})
    try { racine?.querySelector<VideoIos>('video')?.webkitEnterFullscreen?.() } catch { return }
  }

  const wake = () => {
    if (discret || verrou) return
    idle = false
    clearTimeout(minuterie)
    minuterie = setTimeout(() => { idle = lecture && !garder && drag === null && !racine?.querySelector(':focus-visible') }, IDLE_MS)
  }
  const finirDiscret = () => { discret = false; if (!lecture || garder) wake() }
  const resterDiscret = (ms: number) => { clearTimeout(minuterie); minuterie = setTimeout(finirDiscret, ms) }
  $effect(() => {
    void lecture
    void garder
    untrack(() => {
      if (!discret) wake()
      else if (lecture || garder) finirDiscret()
      else resterDiscret(CHARGEMENT_MS)
    })
  })
  const montrerCadenas = (oui: boolean) => {
    cadenas = oui
    clearTimeout(minuterie)
    if (oui) minuterie = setTimeout(() => { cadenas = false }, IDLE_MS)
  }
  const verrouiller = () => { verrou = true; idle = true; montrerCadenas(true) }
  const deverrouiller = () => { verrou = false; wake() }

  let reveil = false
  let masquage = false
  const reveiller = () => { reveil = masquage = false; wake() }
  function appui(e: PointerEvent) {
    if (verrou) return
    masquage = !idle && !garder && e.pointerType !== 'mouse' && !!(e.target as Element).closest('.lecteur-media')
    const endormi = idle && e.pointerType !== 'mouse'
    discret = endormi && !!(e.target as Element).closest('button, a')
    reveil = endormi && !discret
    if (discret) resterDiscret(IDLE_MS)
    else if (!reveil) wake()
  }
  function clic(e: MouseEvent) {
    if (!reveil && !masquage) return
    e.preventDefault()
    e.stopPropagation()
    if (reveil) return reveiller()
    masquage = false
    idle = true
    clearTimeout(minuterie)
  }
  $effect(() => () => clearTimeout(minuterie))

  $effect(() => {
    const b = barre
    if (!b || typeof ResizeObserver === 'undefined') { hauteurBarre = b?.offsetHeight ?? 0; return }
    const o = new ResizeObserver(() => { hauteurBarre = b.offsetHeight })
    o.observe(b)
    return () => o.disconnect()
  })

  const ACTIONS: Record<Shortcut, () => void> = {
    toggle: () => ontoggle(),
    back: () => aller(position - SEEK_STEP),
    forward: () => aller(position + SEEK_STEP),
    louder: () => regler(pas(volume, muet, VOLUME_STEP)),
    quieter: () => regler(pas(volume, muet, -VOLUME_STEP)),
    mute: () => regler(basculeSon(volume, muet)),
    fullscreen: () => basculerPlein(),
    skip: () => onsaut?.(),
  }
  const permise = (a: Shortcut) => {
    if (a === 'toggle' || a === 'back' || a === 'forward') return pilotable && commandes
    if (a === 'fullscreen') return pleinEcran
    if (a === 'skip') return sautable && !!onsaut
    return true
  }

  function touche(e: KeyboardEvent) {
    const action = shortcut(e)
    if (!action || verrou || e.defaultPrevented || !raccourcis || !permise(action)) return
    const t = e.target instanceof HTMLElement ? e.target : null
    const dedans = !!t && !!racine?.contains(t)
    if (!dedans && (!globaux.includes(action) || surcoucheOuverte())) return
    if (t?.isContentEditable || t?.matches('textarea, select, input:not([type="range"])')) return
    if ((e.key === ' ' || e.key.startsWith('Arrow')) && t?.matches('button, a, input') && t.matches(':focus-visible')) return
    e.preventDefault()
    if (e.key === ' ' && t?.matches('button, a')) t.blur()
    ACTIONS[action]()
    wake()
  }
</script>

<svelte:window onkeydown={touche} />
{#snippet piste()}
  <input class="lecteur-range lecteur-position" style="--p:{pct(affiche, d)};--piste:{seekTrack(affiche, d, tampon)}" type="range" min="0" max={Math.max(d, 1)} step="any" value={affiche} disabled={!pilotable || !d} aria-label="Position dans la vidéo"
    oninput={(e) => (drag = Number(e.currentTarget.value))}
    onchange={(e) => { aller(Number(e.currentTarget.value)); drag = null }} />
{/snippet}
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="lecteur {classe}" class:idle class:verrouille={verrou} class:lecteur--compact={compact} style:--lecteur-barre="{commandes ? hauteurBarre : 0}px" bind:this={racine} onpointermove={() => { if (!reveil) wake() }} onpointerdowncapture={appui} onclickcapture={clic} onpointercancel={reveiller} oncontextmenu={reveiller} onkeydown={wake} onfocusin={wake} role="group" aria-label={label}>
  {#if haut}<div class="lecteur-haut">{@render haut()}</div>{/if}
  <div class="lecteur-media">{@render children()}</div>
  {#if milieu === 'lecture'}
    <button class="lecteur-grand" onclick={ontoggle} aria-label="Lecture"><Icon name="lecture" size={34} /></button>
  {:else if milieu === 'chargement'}
    <span class="plbls-spinner lecteur-attente" role="status" aria-label="Chargement"></span>
  {/if}
  {@render calques?.()}
  {#if commandes}
    <div class="lecteur-barre" role="group" aria-label="Lecture" bind:this={barre}>
      {#if !compact}{@render piste()}{/if}
      <button class="lecteur-btn" disabled={!pilotable} onclick={ontoggle} aria-label={lecture ? 'Pause' : 'Lecture'} title={raccourcis ? 'Espace ou K' : undefined} aria-keyshortcuts={raccourcis ? 'Space K' : undefined}><Icon name={lecture ? 'pause' : 'lecture'} size={22} /></button>
      {#if sauts}
        <button class="lecteur-pastille" disabled={!pilotable || !d} onclick={() => aller(position - SEEK_STEP)} aria-label="Reculer de 10 secondes" title={raccourcis ? 'Flèche gauche ou J' : undefined} aria-keyshortcuts={raccourcis ? 'ArrowLeft J' : undefined}>−10 s</button>
        <button class="lecteur-pastille" disabled={!pilotable || !d} onclick={() => aller(position + SEEK_STEP)} aria-label="Avancer de 10 secondes" title={raccourcis ? 'Flèche droite ou L' : undefined} aria-keyshortcuts={raccourcis ? 'ArrowRight L' : undefined}>+10 s</button>
      {/if}
      <span class="lecteur-temps v-mono">{clock(affiche)}{d ? ` / ${clock(d)}` : ''}</span>
      {#if compact}{@render piste()}{/if}
      {#if titre}<div class="lecteur-titre">{@render titre()}</div>{:else if !compact}<span class="lecteur-espace"></span>{/if}
      <button class="lecteur-btn" onclick={() => regler(basculeSon(volume, muet))} aria-label={muet ? 'Rétablir le son' : 'Couper le son'} aria-pressed={muet} title={raccourcis ? 'M' : undefined} aria-keyshortcuts={raccourcis ? 'M' : undefined}><Icon name={muet ? 'volcoupe' : 'volmax'} size={20} /></button>
      <input class="lecteur-range lecteur-volume" style="--p:{muet ? 0 : volume}%" type="range" min="0" max="100" value={muet ? 0 : volume} aria-label="Volume" title={raccourcis ? 'Flèches haut et bas' : undefined}
        oninput={(e) => { const v = Number(e.currentTarget.value); regler({ volume: v, muet: v === 0 }) }} />
      {#if options}<div class="lecteur-options">{@render options()}</div>{/if}
      {#if !compact}<button class="lecteur-btn lecteur-cadenas" onclick={verrouiller} aria-label="Verrouiller les commandes"><Icon name="cadenas" size={20} /></button>{/if}
      {#if pleinEcran && pleinPossible}<button class="lecteur-btn" onclick={basculerPlein} aria-label="Plein écran" title={raccourcis ? 'F' : undefined} aria-keyshortcuts={raccourcis ? 'F' : undefined}><Icon name="agrandir" size={20} /></button>{/if}
      {#if fin}<div class="lecteur-fin">{@render fin()}</div>{/if}
    </div>
  {/if}
  {#if verrou}
    <div class="lecteur-verrou">
      <button class="lecteur-verrou-voile" aria-label="Commandes verrouillées, afficher le déverrouillage" onclick={() => montrerCadenas(!cadenas)}></button>
      {#if cadenas}<button class="lecteur-pastille lecteur-deverrouiller" onclick={deverrouiller}><Icon name="cadenas" size={16} /> Déverrouiller</button>{/if}
    </div>
  {/if}
</div>
