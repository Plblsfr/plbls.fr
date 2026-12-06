<script lang="ts">
  import Icon from './Icon.svelte'
  import Avatar from './Avatar.svelte'
  import Quality from './Quality.svelte'
  import UpdateNotice from './UpdateNotice.svelte'
  import NouveautesNotice from './nouveautes/NouveautesNotice.svelte'
  import MusicMini from '../blocks/musique/MusicMini.svelte'
  import SoloMini from '../blocks/videos/SoloMini.svelte'
  import VoiceControls from '../blocks/vocal/VoiceControls.svelte'
  import SillonMini from '../sections/sillon/SillonMini.svelte'
  import { solo } from '../blocks/videos/solo.svelte'
  import { voice } from '../blocks/vocal/voice.svelte'
  import { lecteur } from '../sections/sillon/sillon.svelte'
  import { app } from '../lib/store.svelte'
  import { hrefs } from '../lib/route.svelte'
  import { STATUS_LABEL } from '../lib/format'
  import { ctxmenu, menuFrom } from '../lib/ctxmenu.svelte'
  import { menuMoi } from './SidePanel.svelte'

  let { serverId, onsettings, compact = false }: { serverId: string; onsettings: () => void; compact?: boolean } = $props()

  const voiceChannel = $derived(voice.channelId ? app.channel(voice.channelId) : null)
  let meBtn = $state<HTMLElement>()
  const mic = $derived(voice.muted ? 'Réactiver le micro' : 'Couper le micro')
  const ear = $derived(voice.deafened ? 'Réactiver le son' : 'Sourdine casque')
  const openMeMenu = () => menuFrom(meBtn!, menuMoi(serverId), true)
  const enVocal = $derived(voice.state !== 'idle' && !!voiceChannel)
  const musiqueIci = $derived(enVocal && app.on('musique') && !!voice.channelId && !!app.music[voice.channelId]?.state?.meta)
  const joue = $derived(enVocal || musiqueIci || !!solo.current || !!lecteur.piste)
  const sousTitre = $derived(app.activityOf(app.meId) ? `🎮 ${app.activityOf(app.meId)}` : app.listeningOf(app.meId) ? `🎵 Écoute ${app.listeningOf(app.meId)}` : STATUS_LABEL[app.presenceOf(app.meId)])
</script>

{#if compact}
  <div class="dock-compact">
    {#if enVocal && voiceChannel}
      <a class="ib sm" href={hrefs.channel(voiceChannel.server.id, voiceChannel.channel.id)} aria-label="Vocal connecté : {voiceChannel.channel.name}" title="{voiceChannel.channel.name} · {voiceChannel.server.name}"><Icon name="onde" size={16} /></a>
      <button class="ib sm" class:off={voice.muted} onclick={() => voice.toggleMute()} aria-label={mic} title={mic}><Icon name={voice.muted ? 'mic-off' : 'mic'} size={16} /></button>
      <button class="ib sm" class:off={voice.deafened} onclick={() => voice.toggleDeafen()} aria-label={ear} title={ear}><Icon name={voice.deafened ? 'headphones-off' : 'headphones'} size={16} /></button>
    {/if}
    <button class="dock-moi" bind:this={meBtn} onclick={openMeMenu} aria-haspopup="menu" aria-expanded={ctxmenu.at?.up === true} aria-label={app.pseudo} title={app.pseudo}>
      <Avatar pseudo={app.pseudo} userId={app.meId} size="sm" status={app.presenceOf(app.meId)} speaking={!!voice.speaking[app.meId] && !voice.muted} />
    </button>
    <button class="ib sm" onclick={onsettings} aria-label="Paramètres" title="Paramètres"><Icon name="reglages" size={18} /></button>
  </div>
{:else}
<div class="dock-w">
  {#if joue}
    <div class="dock">
      {#if musiqueIci && voice.channelId}<MusicMini channelId={voice.channelId} salon />{/if}
      <SoloMini />
      <SillonMini />
      {#if enVocal && voiceChannel}
        <div class="voice-bar" role="region" aria-label="Vocal">
          <div class="voice-head">
            <span class="live-dot" class:wait={voice.state === 'connecting'} aria-hidden="true"></span>
            <a class="voice-where" href={hrefs.channel(voiceChannel.server.id, voiceChannel.channel.id)}>
              <strong>{voice.state === 'connecting' ? 'Connexion…' : 'Vocal connecté'}</strong>
              <span class="truncate">{voiceChannel.channel.name} · {voiceChannel.server.name}</span>
            </a>
            <Quality q={app.meId ? voice.quality[app.meId] : undefined} />
          </div>
          <VoiceControls panel />
        </div>
      {/if}
    </div>
  {/if}

  <UpdateNotice />
  <NouveautesNotice />

  <div class="me-bar">
    <button class="me-id" bind:this={meBtn} onclick={openMeMenu} aria-haspopup="menu" aria-expanded={ctxmenu.at?.up === true} title={app.pseudo}>
      <Avatar pseudo={app.pseudo} userId={app.meId} size="sm" status={app.presenceOf(app.meId)} speaking={!!voice.speaking[app.meId] && !voice.muted} />
      <span class="me-text">
        <strong>{app.pseudo}</strong>
        <span>{sousTitre}</span>
      </span>
    </button>
    {#if voice.state === 'idle'}
    <button class="ib sm" class:off={voice.muted} disabled={voice.state === 'idle'} onclick={() => voice.toggleMute()} aria-label={mic} title={voice.state === 'idle' ? 'Micro (hors vocal)' : mic}><Icon name={voice.muted ? 'mic-off' : 'mic'} size={16} /></button>
    <button class="ib sm" class:off={voice.deafened} disabled={voice.state === 'idle'} onclick={() => voice.toggleDeafen()} aria-label={ear} title={voice.state === 'idle' ? 'Casque (hors vocal)' : ear}><Icon name={voice.deafened ? 'headphones-off' : 'headphones'} size={16} /></button>
    {/if}
    <button class="ib sm" onclick={onsettings} aria-label="Paramètres" title="Paramètres"><Icon name="reglages" size={18} /></button>
  </div>
</div>
{/if}

<style>
  .dock-compact { display: flex; flex-direction: column; align-items: center; gap: 4px; padding: var(--espace-2) 0 env(safe-area-inset-bottom); color: var(--dock-texte); }
  .dock-compact .ib { color: inherit; }
  .dock-compact .ib:hover:not(:disabled) { background: color-mix(in srgb, var(--dock-texte) 12%, transparent); color: inherit; }
  .dock-moi { display: grid; place-items: center; padding: 3px; border: 0; border-radius: 50%; background: transparent; cursor: pointer; }
  .dock-moi:focus-visible { outline: 2px solid var(--rose-fonce); outline-offset: 2px; }
</style>
