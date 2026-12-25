<script lang="ts">
  import { BoutonIcone } from '@plbls/ui-svelte'
  import { app } from '../lib/store.svelte'
  import { BOT_ID, phraseVocal } from '../lib/format'
  import { isVoiceKind } from '../lib/types'
  import Avatar from './Avatar.svelte'
  import MessageList from './MessageList.svelte'
  import Composer from './Composer.svelte'
  import { openSearch } from '../lib/search.svelte'
  import { marge } from '../lib/marge.svelte'

  let { convKey, title, isDM, sujet = '', margeDispo = false, onmenu }: {
    convKey: string
    title: string
    isDM: boolean
    sujet?: string
    margeDispo?: boolean
    onmenu: () => void
  } = $props()

  // Compte système « Estompe » (notes de version) : lecture seule, le serveur refuse aussi les envois.
  const readonly = $derived(app.dms.find((d) => `d:${d.id}` === convKey)?.other.id === BOT_ID)
  const canSend = $derived(app.canConv(convKey, 'send_messages'))
  const epingles = $derived(marge.visible && marge.onglet === 'epingles')
  const serveur = $derived(convKey.startsWith('c:') ? app.channel(convKey.slice(2))?.server : undefined)
  const detail = $derived(serveur ? app.details[serveur.id] : undefined)
  const dm = $derived(isDM ? app.dms.find((d) => `d:${d.id}` === convKey) : undefined)
  const presents = $derived(detail?.members.filter((m) => app.presenceOf(m.id) !== 'off') ?? [])
  const vocal = $derived(phraseVocal((detail?.channels ?? []).filter((c) => isVoiceKind(c.kind)).map((c) => ({ nom: c.name, pseudos: (app.voice[c.id] ?? []).map((p) => app.nomDe(p.user_id, p.pseudo, serveur?.id)) }))))
  const typers = $derived(app.typingNames(convKey))
  const typingText = $derived(
    typers.length === 0 ? '' : typers.length === 1 ? `${typers[0]} est en train d'écrire…` : typers.length === 2 ? `${typers[0]} et ${typers[1]} écrivent…` : 'Plusieurs personnes écrivent…',
  )
</script>

<header class="main-head">
  <BoutonIcone icone="menu" label="Menu" nonLus={app.totalNotifs} class="burger" onclick={onmenu} />
  {#if detail && presents.length}
    <span class="main-head-faces" aria-hidden="true">{#each presents.slice(0, 3) as m (m.id)}<Avatar pseudo={m.pseudo} userId={m.id} serverId={detail.server.id} size="sm" />{/each}</span>
  {:else if dm}
    <span class="main-head-faces" aria-hidden="true"><Avatar pseudo={dm.other.pseudo} userId={dm.other.id} size="sm" status={app.presenceOf(dm.other.id)} /></span>
  {/if}
  <div class="main-head-t main-head-t--etat">
    <h1 class="v-ell" title={sujet || undefined}>{isDM ? '@' : '#'} {title}</h1>
    {#if detail || sujet}
      <span class="main-head-sujet v-ell">
        {#if detail}<span class="main-head-serveur">{detail.server.name} · </span><span class="main-head-enligne">{presents.length} en ligne</span>{#if vocal}{' · '}{vocal}{/if}{#if sujet}{' · '}{/if}{/if}{#if sujet}<span title={sujet}>{sujet}</span>{/if}
      </span>
    {/if}
  </div>
  <div class="main-head-actions">
    <BoutonIcone icone="cherche" label="Rechercher" raccourci="Ctrl+K" onclick={openSearch} />
    <BoutonIcone icone="pin" label="Messages épinglés" onclick={() => marge.basculerEpingles()} actif={epingles} />
    {#if margeDispo}<BoutonIcone icone={detail ? 'gens' : 'panneau'} label={marge.visible ? 'Masquer le panneau' : 'Afficher le panneau'} raccourci="Ctrl+." onclick={() => marge.basculer()} actif={marge.visible && !epingles} />{/if}
  </div>
</header>
<MessageList {convKey} />
<div class="typing" aria-live="polite">{typingText}</div>
{#if readonly}
  <!-- lecture seule -->
{:else if canSend}
  <Composer {convKey} placeholder={isDM ? `Message à ${title}` : `Message à #${title}`} />
{:else}
  <p class="v-mute small" style="padding: 0.75rem 1rem">Tu n'as pas la permission d'écrire dans ce salon.</p>
{/if}
