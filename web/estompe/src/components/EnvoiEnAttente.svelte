<script lang="ts">
  import { Icon, Loader } from '@plbls/ui-svelte'
  import { app } from '../lib/store.svelte'
  import { renderMarkdown } from '../lib/markdown'
  import { emojis } from '../blocks/emojis/emojis.svelte'
  import type { Envoi } from '../lib/envois.svelte'

  let { envoi: e, pseudos }: { envoi: Envoi; pseudos: string[] } = $props()

  const serveurId = $derived(e.key.startsWith('c:') ? app.channel(e.key.slice(2))?.server.id : undefined)
  const html = $derived(renderMarkdown(e.content, pseudos, emojis.names(), (p) => app.nomDuPseudo(e.key, p)))
</script>

<article class="msg mine head envoi" class:envoi--echec={!!e.erreur} data-envoi={e.id}>
  <div class="msg-gutter"></div>
  <div class="msg-col">
    {#if e.reponse}
      <span class="reply-ref"><Icon name="repondre" size={14} /><span class="reply-author">{app.nomDe(e.reponse.author.id, e.reponse.author.pseudo, serveurId)}</span><span class="reply-text">{e.reponse.content}</span></span>
    {/if}
    {#if e.content}<div class="msg-body">{@html html}</div>{/if}
    {#if e.fichiers.length}
      <div class="attachments">
        {#each e.fichiers as f (f.key)}
          {#if f.preview && !f.video}<span class="thumb"><img src={f.preview} alt={f.name} /></span>{:else}<span class="file-chip"><Icon name={f.video ? 'film' : 'trombone'} size={15} /> <span class="v-ell">{f.name}</span></span>{/if}
        {/each}
      </div>
    {/if}
    {#if e.erreur}
      <div class="envoi-etat" role="alert">
        <span>Non envoyé. {e.erreur}</span>
        <button class="v-btn sm sec" onclick={() => app.envois.relancer(e.id)}>Réessayer</button>
        <button class="v-btn sm ghost" onclick={() => app.envois.retirer(e.id)}>Supprimer</button>
      </div>
    {:else}
      <div class="envoi-etat"><Loader size="sm" label="Envoi en cours" /><span aria-hidden="true">Envoi…</span></div>
    {/if}
  </div>
</article>
