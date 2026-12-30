<script lang="ts">
  import { Bouton, BoutonIcone, Icon, pluriel } from '@plbls/ui-svelte'
  import { api } from '../lib/api'
  import { app } from '../lib/store.svelte'
  import { hrefs, router } from '../../../socle/lib/route.svelte'
  import { notify } from '../../../socle/lib/ui'
  import { solo } from '../blocks/videos/solo.svelte'
  import { expectedPosition } from '../blocks/regarder-ensemble/watch'
  import { voice } from '../blocks/vocal/voice.svelte'
  import { etatAppel } from '../blocks/vocal/appel'

  let { onouvrir }: { onouvrir: () => void } = $props()

  const salon = $derived(voice.channelId && voice.state !== 'idle' ? app.channel(voice.channelId) : null)
  const surPlace = $derived(router.page.name === 'channel' && router.page.channelId === voice.channelId)
  const appel = $derived(surPlace ? null : salon)
  const gens = $derived(appel ? (app.voice[appel.channel.id] ?? []).filter((p) => !p.user_id.endsWith('#screen')).length : 0)
  const parle = $derived(!!appel && app.can(appel.server.id, 'speak', appel.channel.id))
  const etat = $derived(etatAppel({ connexion: voice.state === 'connecting', reconnexion: voice.reconnexion, partage: voice.screen, sourd: voice.deafened, muet: voice.muted, parle }))
  const mic = $derived(voice.muted ? 'Réactiver le micro' : 'Couper le micro')

  const seance = $derived(appel && app.on('musique') ? app.music[appel.channel.id] : undefined)
  const titre = $derived(solo.current?.title ?? seance?.state.meta?.title ?? '')
  const joue = $derived(solo.current ? solo.playing : !!seance?.state.playing)
  const pilote = $derived(!!solo.current || (!!seance?.state.meta && (!seance.state.host_only || seance.state.host === app.meId)))

  function basculer() {
    if (solo.current) return solo.toggle()
    if (!appel || !seance) return
    void api.watchAction(appel.channel.id, joue ? 'pause' : 'play', { position: expectedPosition(seance.state, seance.offset) }, 'music').catch((e) => notify.error(e))
  }
</script>

{#if appel || solo.current}
  <div class="barre-appel" role="region" aria-label={appel ? 'Appel en cours' : 'Musique en cours'}>
    {#if appel}
      <a class="barre-ou" href={hrefs.channel(appel.server.id, appel.channel.id)} title="Revenir dans {appel.channel.name}">
        <span class="barre-nom"><span class="live-dot" class:wait={voice.state === 'connecting' || voice.reconnexion} aria-hidden="true"></span><strong class="v-ell">{appel.channel.name}</strong>{#if gens}<span class="barre-gens">{pluriel(gens, 'personne')}</span>{/if}</span>
        <span class="barre-etat v-ell">{etat}{#if titre}<span class="barre-titre"><Icon name="note" size={12} />{titre}</span>{/if}</span>
      </a>
    {:else if solo.current}
      <button type="button" class="barre-ou" onclick={onouvrir} title="Ouvrir le lecteur">
        <span class="barre-nom"><Icon name="note" size={14} /><strong class="v-ell">{solo.current.title}</strong></span>
        {#if solo.current.artist}<span class="barre-etat v-ell">{solo.current.artist}</span>{/if}
      </button>
    {/if}
    {#if appel && voice.screen}<Bouton compact variante="contour" class="barre-stop" aria-label="Arrêter le partage" onclick={() => voice.requestScreen()}>Arrêter</Bouton>{/if}
    {#if titre && pilote}<BoutonIcone icone={joue ? 'pause' : 'lecture'} label={joue ? 'Mettre la musique en pause' : 'Reprendre la musique'} onclick={basculer} />{/if}
    {#if appel}
      {#if parle}<BoutonIcone icone={voice.muted ? 'micoff' : 'mic'} label={mic} class={voice.muted ? 'barre-coupe' : ''} disabled={voice.state !== 'connected'} onclick={() => void voice.toggleMute()} />{/if}
      <BoutonIcone icone="raccroche" label="Quitter le vocal" class="barre-quitter" onclick={() => void voice.leave()} />
    {:else}
      <BoutonIcone icone="x" label="Arrêter la musique" onclick={() => solo.stop()} />
    {/if}
  </div>
{/if}

<style>
  .barre-appel { flex: none; display: flex; align-items: center; gap: 4px; min-height: 52px; padding: calc(env(safe-area-inset-top) + 4px) max(8px, env(safe-area-inset-right)) 4px max(12px, env(safe-area-inset-left)); background: var(--dock-fond); color: var(--dock-texte); }
  .barre-ou { display: grid; flex: 1; align-content: center; gap: 1px; min-width: 0; min-height: 44px; padding: 0; border: 0; border-radius: var(--r-xs); background: transparent; color: inherit; font: inherit; line-height: 1.25; text-align: left; text-decoration: none; cursor: pointer; }
  .barre-nom { display: flex; align-items: center; gap: 8px; min-width: 0; font-size: 14px; }
  .barre-gens { flex: none; opacity: 0.75; font-size: 13px; }
  .barre-etat { font-size: 13px; opacity: 0.8; }
  .barre-titre { margin-left: 8px; }
  .barre-titre :global(.icon) { margin-right: 3px; vertical-align: -1px; }
  .barre-appel :global(.v-ib) { flex: none; width: 44px; height: 44px; color: inherit; }
  .barre-appel :global(.v-ib:hover:not(:disabled)) { background: color-mix(in srgb, var(--dock-texte) 14%, transparent); color: inherit; }
  .barre-appel :global(.barre-coupe), .barre-appel :global(.barre-coupe:hover:not(:disabled)) { background: var(--dock-texte); color: var(--dock-fond); }
  .barre-appel :global(.barre-quitter), .barre-appel :global(.barre-quitter:hover:not(:disabled)) { background: var(--danger); color: var(--sur-danger); }
  .barre-appel :global(.barre-stop) { flex: none; min-height: 44px; background: transparent; color: inherit; border-color: currentColor; }
  .barre-appel :global(:focus-visible) { outline: 2px solid var(--rose-fonce); outline-offset: -2px; box-shadow: none; }
  @media (max-width: 360px) { .barre-gens { display: none; } }
  :global(.app .main:has(> .barre-appel)) { --entete-haut: 0px; }
  :global(.app .main:has(> .barre-appel) .main-head) { padding-top: 0; }
  :global(html[data-theater] .barre-appel) { display: none; }
</style>
