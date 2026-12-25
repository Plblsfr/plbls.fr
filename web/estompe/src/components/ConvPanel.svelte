<script lang="ts">
  import { Icon, BoutonIcone, Attente, EtatVide } from '@plbls/ui-svelte'
  import { app } from '../lib/store.svelte'
  import { api } from '../lib/api'
  import { renderMarkdown } from '../lib/markdown'
  import { emojis } from '../blocks/emojis/emojis.svelte'
  import { timeOf, dayOf } from '../lib/format'
  import { messageOf, notify } from '../lib/ui'
  import { spoilers } from '../lib/spoilers'
  import type { Message } from '../lib/types'

  let { convKey, onclose }: { convKey: string; onclose: () => void } = $props()

  let results = $state<Message[] | null>(null)
  let erreur = $state('')
  const serveurId = $derived(convKey.startsWith('c:') ? app.channel(convKey.slice(2))?.server.id : undefined)
  const pseudos = $derived([...app.pseudosOf(convKey), ...app.groupMentionsOf(convKey)])

  $effect(() => { void loadPins() })

  async function loadPins() {
    try {
      results = (await api.pins(convKey)).messages
      erreur = ''
    } catch (e) {
      erreur = messageOf(e, 'Impossible de charger les messages épinglés.')
    }
  }

  function jump(id: string) {
    const el = document.querySelector<HTMLElement>(`[data-id="${CSS.escape(id)}"]`)
    if (!el) return notify.info("Ce message est plus haut dans l'historique : remonte la conversation pour le voir.")
    el.scrollIntoView({ block: 'center', behavior: 'smooth' })
    el.classList.add('flash')
    setTimeout(() => el.classList.remove('flash'), 1500)
  }

  async function unpin(id: string) {
    try {
      await api.unpin(id)
      results = results?.filter((m) => m.id !== id) ?? null
      notify.annulable('Message désépinglé.', async () => { await api.pin(id); await loadPins() })
    } catch (e) { notify.error(e, 'Le message n’a pas pu être désépinglé') }
  }
</script>

<aside class="panel-side" aria-label="Messages épinglés">
  <header>
    <h2 class="grow pins-title">Messages épinglés</h2>
    <BoutonIcone icone="x" label="Fermer" taille="sm" tailleIcone={16} onclick={onclose} />
  </header>
  <div class="panel-body">
    {#if results}{#each results as m (m.id)}
      {@const html = renderMarkdown(m.content, pseudos, emojis.names(), (p) => app.nomDuPseudo(convKey, p))}
      <article class="pin-card">
        <div class="pin-meta"><Icon name="epingle" size={13} /><span class="pin-author">{app.nomDe(m.author.id, m.author.pseudo, serveurId)}</span><span class="pin-date">{dayOf(m.created_at)} {timeOf(m.created_at)}</span></div>
        <div class="msg-body" use:spoilers={html}>{@html html}</div>
        {#if m.attachments.length}<div class="pin-files"><Icon name="trombone" size={14} /> {m.attachments.length} fichier{m.attachments.length > 1 ? 's' : ''}</div>{/if}
        <div class="pin-actions">
          <button class="v-btn sm sec" onclick={() => jump(m.id)}>Voir dans la conversation</button>
          <button class="v-btn sm ghost" onclick={() => unpin(m.id)}>Désépingler</button>
        </div>
      </article>
    {:else}
      <EtatVide icone="epingle" titre="Aucun message épinglé">Garde ici ce qu’on cherche souvent : une adresse, un code, une date.</EtatVide>
    {/each}{:else}<Attente texte="Lecture des messages épinglés…" {erreur} reessayer={loadPins} />{/if}
  </div>
</aside>
