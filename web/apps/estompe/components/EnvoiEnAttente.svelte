<script lang="ts">
  import { Icon, Loader, pluriel } from '@plbls/ui-svelte'
  import { app } from '../lib/store.svelte'
  import { apercuCitation, renderMarkdown } from '../lib/markdown'
  import { emojis } from '../blocks/emojis/emojis.svelte'
  import { avancees } from '../blocks/videos/video'
  import type { Envoi } from '../lib/envois.svelte'

  let { envoi: e, pseudos }: { envoi: Envoi; pseudos: string[] } = $props()

  const serveurId = $derived(e.key.startsWith('c:') ? app.channel(e.key.slice(2))?.server.id : undefined)
  let maintenant = $state(Date.now())
  $effect(() => {
    if (!e.attendre) return
    const t = setInterval(() => (maintenant = Date.now()), 500)
    return () => clearInterval(t)
  })
  const reste = $derived(e.attendre ? Math.ceil((e.attendre - maintenant) / 1000) : 0)
  const enRoute = $derived(e.fichiers.find((f) => !f.id && f.video && f.file && avancees.has(f.file))?.file)
  const html = $derived(renderMarkdown(e.content, pseudos, emojis.names(), (p) => app.nomDuPseudo(e.key, p)))
</script>

<article class="msg mine head envoi" class:envoi--echec={!!e.erreur} data-envoi={e.id}>
  <div class="msg-gutter"></div>
  <div class="msg-col">
    {#if e.reponse}
      <span class="reply-ref"><Icon name="repondre" size={14} /><span class="reply-author">{app.nomDe(e.reponse.author.id, e.reponse.author.pseudo, serveurId)}</span><span class="reply-text">{apercuCitation(e.reponse.content)}</span></span>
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
      <div class="envoi-etat" role={e.attendre ? 'status' : 'alert'} aria-live={e.attendre ? 'off' : undefined}>
        <span>{#if reste > 0}Encore {pluriel(reste, 'seconde')} avant le prochain message.{:else if e.attendre}Tu peux l’envoyer maintenant.{:else}Non envoyé. {e.erreur}{/if}</span>
        {#if !e.definitif && reste <= 0}<button class="v-btn sm sec" onclick={() => app.envois.relancer(e.id)}>{e.attendre ? 'Envoyer' : 'Réessayer'}</button>{/if}
        <button class="v-btn sm ghost" onclick={() => app.envois.retirer(e.id)}>Supprimer</button>
      </div>
    {:else}
      <div class="envoi-etat"><Loader size="sm" label="Envoi en cours" /><span aria-hidden="true">Envoi…{enRoute ? ` ${avancees.get(enRoute)} %` : ''}</span></div>
    {/if}
  </div>
</article>
