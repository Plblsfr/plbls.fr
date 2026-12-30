<script lang="ts">
  import { BoutonIcone, Icon } from '@plbls/ui-svelte'
  import { prefs } from '../../../../socle/lib/prefs.svelte'
  import { app } from '../../lib/store.svelte'
  import { router, hrefs } from '../../../../socle/lib/route.svelte'
  import { voice } from './voice.svelte'
  import { fluxApercu } from './stage'
  import { attach, basculerPip, pipAuto, pipDispo, suivrePip } from './video'

  const route = $derived(router.page)
  const surScene = $derived(route.name === 'channel' && route.channelId === voice.channelId)
  const tile = $derived(voice.state === 'connected' && !surScene ? fluxApercu(voice.tiles, voice.pinned, app.meId) : undefined)
  const salon = $derived(app.channel(voice.channelId ?? ''))
  const lien = $derived(salon ? hrefs.channel(salon.server.id, salon.channel.id) : '')
  const pip = pipDispo()

  let video = $state<HTMLVideoElement>()
  let fenetre = $state<HTMLElement>()
  let decalage = $state<{ x: number; y: number } | null>(null)
  let depart = { x: 0, y: 0 }
  let enPip = $state(false)
  let grand = $state(false)

  $effect(() => { const sid = tile?.sid; if (sid) return voice.view(sid) })
  $effect(() => { if (video && pip) return suivrePip(video, (a) => (enPip = a)) })
  $effect(() => { if (video && pip) return pipAuto(video) })

  function saisir(e: PointerEvent) {
    if ((e.target as HTMLElement).closest('button, a')) return
    depart = { x: e.clientX, y: e.clientY }
    decalage = { x: 0, y: 0 }
    ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
  }
  function tirer(e: PointerEvent) {
    if (decalage) decalage = { x: e.clientX - depart.x, y: e.clientY - depart.y }
  }
  function lacher(e: PointerEvent) {
    if (!decalage) return
    const parent = fenetre?.offsetParent?.getBoundingClientRect()
    const r = fenetre?.getBoundingClientRect()
    decalage = null
    if (!parent || !r) return
    const droite = r.left + r.width / 2 > parent.left + parent.width / 2
    const bas = r.top + r.height / 2 > parent.top + parent.height / 2
    prefs.coinEcran = `${bas ? 'bas' : 'haut'}-${droite ? 'droite' : 'gauche'}`
    prefs.save()
    ;(e.currentTarget as HTMLElement).releasePointerCapture(e.pointerId)
  }
  function basculerTaille(e: MouseEvent) {
    if ((e.target as HTMLElement).closest('button, a')) return
    grand = !grand
  }
</script>

{#if tile}
  <div class="scr-mini {prefs.coinEcran}" class:tire={!!decalage} class:grand bind:this={fenetre} style:translate={decalage ? `${decalage.x}px ${decalage.y}px` : undefined}
    role="region" aria-label="Aperçu de l'écran de {tile.name}" onpointerdown={saisir} onpointermove={tirer} onpointerup={lacher} onpointercancel={lacher} ondblclick={basculerTaille}>
    <!-- svelte-ignore a11y_media_has_caption -->
    <video bind:this={video} use:attach={tile} autoplay playsinline muted></video>
    <div class="scr-mini-barre">
      <span class="scr-mini-nom v-ell"><Icon name="ecran" size={14} /> {tile.name}</span>
      {#if lien}<BoutonIcone icone="agrandir" label="Revenir au salon vocal" onclick={() => router.go(lien)} />{/if}
      {#if pip}<BoutonIcone icone="pip" label={enPip ? 'Fermer la fenêtre flottante' : 'Fenêtre flottante hors de Plbls'} actif={enPip} onclick={() => { if (video) basculerPip(video).catch(() => {}) }} />{/if}
      <BoutonIcone icone="x" label="Arrêter de regarder" onclick={() => voice.watch(tile.userId, false)} />
    </div>
  </div>
{/if}

<style>
  .scr-mini { position: absolute; z-index: var(--z-barre); width: clamp(220px, 28vw, 380px); aspect-ratio: 16 / 9; border-radius: var(--r-l); overflow: hidden; background: #0e0c0b; box-shadow: var(--o2); cursor: grab; touch-action: none; user-select: none; transition: inset var(--d) var(--sortie), width var(--d) var(--sortie); }
  .scr-mini.grand { width: min(calc(100% - 32px), 72vw, calc((100dvh - 160px) * 16 / 9)); }
  .scr-mini.tire { cursor: grabbing; transition: none; }
  .scr-mini.bas-droite { right: 16px; bottom: 16px; }
  .scr-mini.bas-gauche { left: 16px; bottom: 16px; }
  .scr-mini.haut-droite { right: 16px; top: 72px; }
  .scr-mini.haut-gauche { left: 16px; top: 72px; }
  :global(.app[data-onglets]) .scr-mini.bas-droite, :global(.app[data-onglets]) .scr-mini.bas-gauche { bottom: calc(80px + env(safe-area-inset-bottom)); }
  :global(.main:has(.composer)) .scr-mini.bas-droite, :global(.main:has(.composer)) .scr-mini.bas-gauche { bottom: calc(96px + env(safe-area-inset-bottom)); }
  :global(.main:has(> .barre-appel)) .scr-mini.haut-droite, :global(.main:has(> .barre-appel)) .scr-mini.haut-gauche { top: calc(124px + env(safe-area-inset-top)); }
  .scr-mini video { width: 100%; height: 100%; display: block; object-fit: contain; pointer-events: auto; }
  .scr-mini-barre { position: absolute; inset: 0 0 auto; display: flex; align-items: center; gap: 2px; padding: 6px; background: linear-gradient(rgb(0 0 0 / 55%), transparent); color: #f1ece6; opacity: 0; transition: opacity var(--d) var(--sortie); }
  .scr-mini:hover .scr-mini-barre, .scr-mini:focus-within .scr-mini-barre { opacity: 1; }
  @media (hover: none) { .scr-mini-barre { opacity: 1; } }
  .scr-mini-nom { flex: 1; display: inline-flex; align-items: center; gap: 6px; min-width: 0; padding-left: 4px; font-size: 13px; font-weight: 600; }
  .scr-mini-barre :global(.v-ib) { color: inherit; }
</style>
