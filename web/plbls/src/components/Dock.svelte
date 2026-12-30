<script lang="ts">
  import { Icon, ctxmenu, menuFrom, Bouton, BoutonIcone } from '@plbls/ui-svelte'
  import Avatar from '../../../apps/estompe/components/Avatar.svelte'
  import Quality from '../../../apps/estompe/components/Quality.svelte'
  import UpdateNotice from './UpdateNotice.svelte'
  import NouveautesNotice from './nouveautes/NouveautesNotice.svelte'
  import MusicMini from '../../../apps/estompe/blocks/musique/MusicMini.svelte'
  import SoloMini from '../../../apps/estompe/blocks/videos/SoloMini.svelte'
  import VoiceAlerte from '../../../apps/estompe/blocks/vocal/VoiceAlerte.svelte'
  import VoiceControls from '../../../apps/estompe/blocks/vocal/VoiceControls.svelte'
  import { solo } from '../../../apps/estompe/blocks/videos/solo.svelte'
  import { voice } from '../../../apps/estompe/blocks/vocal/voice.svelte'
  import { app } from '../../../apps/estompe/lib/store.svelte'
  import { hrefs, router } from '../../../socle/lib/route.svelte'
  import { STATUS_LABEL } from '../../../socle/lib/format'
  import { menuMoi } from './SidePanel.svelte'

  let { serverId, onsettings, compact = false, sansCompte = false }: { serverId: string; onsettings: () => void; compact?: boolean; sansCompte?: boolean } = $props()

  const discussions = $derived(app.phase !== 'sections')
  const nom = $derived(discussions ? app.pseudo : app.compte.nom)

  const voiceChannel = $derived(voice.channelId ? app.channel(voice.channelId) : null)
  let meBtn = $state<HTMLElement>()
  const mic = $derived(voice.muted ? 'Réactiver le micro' : 'Couper le micro')
  const ear = $derived(voice.deafened ? 'Réactiver le son' : 'Couper le son')
  const openMeMenu = () => menuFrom(meBtn!, menuMoi(serverId), true)
  const enVocal = $derived(voice.state !== 'idle' && !!voiceChannel)
  const voitLeSalon = $derived(router.current.name === 'channel' && router.current.channelId === voice.channelId)
  const musiqueIci = $derived(enVocal && app.on('musique') && !!voice.channelId && !!app.music[voice.channelId]?.state?.meta)
  const joue = $derived(enVocal || musiqueIci || !!solo.current)
  const sousTitre = $derived(app.activityOf(app.meId) ? `🎮 ${app.activityOf(app.meId)}` : app.listeningOf(app.meId) ? `🎵 Écoute ${app.listeningOf(app.meId)}` : STATUS_LABEL[app.presenceOf(app.meId)])
</script>

{#if compact}
  <div class="dock-compact">
    {#if enVocal && voiceChannel}
      <a class="v-ib sm" href={hrefs.channel(voiceChannel.server.id, voiceChannel.channel.id)} aria-label="Vocal connecté : {voiceChannel.channel.name}" title="{voiceChannel.channel.name} · {voiceChannel.server.name}"><Icon name="onde" size={16} /></a>
      <button class="v-ib sm" class:off={voice.muted} onclick={() => voice.toggleMute()} aria-label={mic} title={mic}><Icon name={voice.muted ? 'mic-off' : 'mic'} size={16} /></button>
      <button class="v-ib sm" class:off={voice.deafened} onclick={() => voice.toggleDeafen()} aria-label={ear} title={ear}><Icon name={voice.deafened ? 'headphones-off' : 'headphones'} size={16} /></button>
    {/if}
    <button class="dock-moi" bind:this={meBtn} onclick={openMeMenu} aria-haspopup="menu" aria-expanded={ctxmenu.at?.up === true} aria-label={nom} title={nom}>
      <Avatar pseudo={nom} userId={app.meId} size="sm" status={discussions ? app.presenceOf(app.meId) : undefined} speaking={!!voice.speaking[app.meId] && !voice.muted} />
    </button>
    <BoutonIcone icone="reglages" label="Paramètres" taille="sm" tailleIcone={18} onclick={onsettings} />
  </div>
{:else}
<div class="dock-w">
  {#if joue}
    <div class="dock">
      {#if musiqueIci && voice.channelId}<MusicMini channelId={voice.channelId} salon />{/if}
      <SoloMini />
      {#if enVocal && voiceChannel}
        <div class="voice-bar" role="region" aria-label="Vocal">
          <div class="voice-head">
            <span class="live-dot" class:wait={voice.state === 'connecting' || voice.reconnexion} aria-hidden="true"></span>
            <a class="voice-where" href={hrefs.channel(voiceChannel.server.id, voiceChannel.channel.id)}>
              <strong>{voice.state === 'connecting' ? 'Connexion…' : voice.reconnexion ? 'Reconnexion…' : voice.screen ? 'Tu partages ton écran' : 'Vocal connecté'}</strong>
              <span class="v-ell">{voiceChannel.channel.name} · {voiceChannel.server.name}</span>
            </a>
            {#if voice.screen}<Bouton compact variante="contour" class="voice-stop" aria-label="Arrêter le partage" onclick={() => voice.requestScreen()}>Arrêter</Bouton>{:else}<Quality q={app.meId ? voice.quality[app.meId] : undefined} ms={voice.latence} />{/if}
          </div>
          {#if !voitLeSalon}<VoiceAlerte />{/if}
          <VoiceControls panel />
        </div>
      {/if}
    </div>
  {/if}

  <UpdateNotice />
  {#if !sansCompte}
    <NouveautesNotice />
    <div class="me-bar">
      <button class="me-id" bind:this={meBtn} onclick={openMeMenu} aria-haspopup="menu" aria-expanded={ctxmenu.at?.up === true} title={nom}>
        <Avatar pseudo={nom} userId={app.meId} size="sm" status={discussions ? app.presenceOf(app.meId) : undefined} speaking={!!voice.speaking[app.meId] && !voice.muted} />
        <span class="me-text">
          <strong>{nom}</strong>
          {#if discussions}<span>{sousTitre}</span>{/if}
        </span>
      </button>
      {#if discussions && voice.state === 'idle'}
      <button class="v-ib sm" class:off={voice.muted} disabled={voice.state === 'idle'} onclick={() => voice.toggleMute()} aria-label={mic} title={voice.state === 'idle' ? 'Micro (hors vocal)' : mic}><Icon name={voice.muted ? 'mic-off' : 'mic'} size={16} /></button>
      <button class="v-ib sm" class:off={voice.deafened} disabled={voice.state === 'idle'} onclick={() => voice.toggleDeafen()} aria-label={ear} title={voice.state === 'idle' ? 'Casque (hors vocal)' : ear}><Icon name={voice.deafened ? 'headphones-off' : 'headphones'} size={16} /></button>
      {/if}
      <BoutonIcone icone="reglages" label="Paramètres" taille="sm" tailleIcone={18} onclick={onsettings} />
    </div>
  {/if}
</div>
{/if}

<style>
  .dock-compact { display: flex; flex-direction: column; align-items: center; gap: 4px; padding: var(--espace-2) 0 env(safe-area-inset-bottom); color: var(--dock-texte); }
  .dock-compact :global(.v-ib) { color: inherit; }
  .dock-compact :global(.v-ib):hover:not(:disabled) { background: color-mix(in srgb, var(--dock-texte) 12%, transparent); color: inherit; }
  .dock-moi { display: grid; place-items: center; padding: 3px; border: 0; border-radius: 50%; background: transparent; cursor: pointer; }
  .dock-moi:focus-visible { outline: 2px solid var(--rose-fonce); outline-offset: 2px; }
</style>
