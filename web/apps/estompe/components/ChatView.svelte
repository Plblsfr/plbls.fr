<script lang="ts">
  import { app } from '../lib/store.svelte'
  import { BOT_ID } from '../../../socle/lib/format'
  import EnteteSalon from './EnteteSalon.svelte'
  import MessageList from './MessageList.svelte'
  import Composer from './Composer.svelte'

  let { convKey, title, sujet = '', onmenu }: { convKey: string; title: string; sujet?: string; onmenu: () => void } = $props()

  // Compte système « Estompe » (notes de version) : lecture seule, le serveur refuse aussi les envois.
  const readonly = $derived(app.dms.find((d) => `d:${d.id}` === convKey)?.other.id === BOT_ID)
  const canSend = $derived(app.canConv(convKey, 'send_messages'))
  const typers = $derived(app.typingNames(convKey))
  const typingText = $derived(
    typers.length === 0 ? '' : typers.length === 1 ? `${typers[0]} est en train d'écrire…` : typers.length === 2 ? `${typers[0]} et ${typers[1]} écrivent…` : 'Plusieurs personnes écrivent…',
  )
</script>

<EnteteSalon {convKey} {title} {sujet} {onmenu} />
<MessageList {convKey} />
<div class="typing" aria-live="polite">{typingText}</div>
{#if readonly}
  <p class="salon-note">Ce compte envoie seulement les nouveautés.</p>
{:else if canSend}
  <Composer {convKey} />
{:else}
  <p class="salon-note">Tu n'as pas la permission d'écrire dans ce salon.</p>
{/if}
