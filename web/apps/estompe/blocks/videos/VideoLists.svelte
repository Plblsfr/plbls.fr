<script lang="ts">
  import { Icon, confirmer, menuFrom, Interrupteur, EtatVide, BoutonIcone, Bouton, type MenuItem } from '@plbls/ui-svelte'
  import { api } from '../../lib/api'
  import { app } from '../../lib/store.svelte'
  import { notify } from '../../../../socle/lib/ui'
  import { listPosts, moved, playable, playLink } from './videos'
  import { PROVIDER_LABEL } from '../../../../socle/lecture/providers'
  import { solo } from './solo.svelte'
  import type { SessionKind, VideoList, VideoPost } from '../../lib/types'

  let { channelId, serverId, lists, posts, onwatch, onplan }: {
    channelId: string; serverId: string; lists: VideoList[]; posts: VideoPost[]
    onwatch: (links: string[], kind?: SessionKind) => void; onplan: (listId: string) => void
  } = $props()

  const fail = (e: unknown) => notify.error(e, 'Action impossible')
  const canEdit = $derived(app.can(serverId, 'send_messages', channelId))
  const canPlan = $derived(app.can(serverId, 'organize_watch', channelId))
  const canDelete = (l: VideoList) => l.created_by === app.meId || app.can(serverId, 'manage_messages', channelId)
  // liste réservée à son propriétaire : les autres la lisent sans la modifier
  const canEditList = (l: VideoList) => canEdit && (l.collaborative || canDelete(l))
  let name = $state('')
  let collaborative = $state(true)
  let renaming = $state<Record<string, string>>({})

  async function create(e: Event) {
    e.preventDefault()
    const n = name.trim()
    if (!n) return
    try { await api.videoListCreate(channelId, n, collaborative); name = '' } catch (err) { fail(err) }
  }
  const save = (l: VideoList, ids: string[]) => void api.videoListItems(channelId, l.id, ids).catch(fail)
  async function rename(l: VideoList) {
    const n = renaming[l.id]?.trim()
    delete renaming[l.id]
    if (n && n !== l.name) await api.videoListRename(channelId, l.id, n).catch(fail)
  }
  async function remove(l: VideoList) {
    if (await confirmer({ titre: 'Supprimer la liste', message: `Supprimer la liste « ${l.name} » ? Les vidéos restent dans le salon.`, action: 'Supprimer la liste', destructif: true })) await api.videoListDelete(channelId, l.id).catch(fail)
  }
  const menuListe = (l: VideoList): MenuItem[] => [
    { label: 'Renommer', run: () => (renaming[l.id] = l.name) },
    ...(canDelete(l) ? [
      { label: l.collaborative ? 'Réserver à son propriétaire' : 'Rendre collaborative', run: () => void api.videoListRename(channelId, l.id, l.name, !l.collaborative).catch(fail) },
      { label: 'Supprimer la liste', danger: true, run: () => void remove(l) },
    ] : []),
  ]
  const menuVideo = (l: VideoList, ids: string[], i: number): MenuItem[] => [
    ...(i > 0 ? [{ label: 'Monter', run: () => save(l, moved(ids, i, -1)) }] : []),
    ...(i < ids.length - 1 ? [{ label: 'Descendre', run: () => save(l, moved(ids, i, 1)) }] : []),
    { label: 'Retirer de la liste', run: () => save(l, ids.toSpliced(i, 1)) },
  ]
</script>

<div class="stack vlists">
  {#if canEdit}
    <form class="vlist-new" onsubmit={create}>
      <input class="plbls-input grow" bind:value={name} maxlength="60" placeholder="Nom de la nouvelle liste" aria-label="Nom de la nouvelle liste" />
      <Interrupteur bind:checked={collaborative}>Collaborative</Interrupteur>
      <Bouton type="submit" disabled={!name.trim()}>Créer</Bouton>
    </form>
  {/if}
  {#each lists as l (l.id)}
    {@const items = listPosts(l, posts)}
    {@const links = items.filter((p) => playable(p) && p.provider !== 'ytmusic').map(playLink)}
    {@const tunes = items.filter((p) => p.provider === 'ytmusic').map(playLink)}
    <section class="vlist">
      <header class="vlist-head">
        {#if l.id in renaming}
          <input class="plbls-input grow" bind:value={renaming[l.id]} maxlength="60" aria-label="Nouveau nom de la liste" onkeydown={(e) => { if (e.key === 'Enter') void rename(l); if (e.key === 'Escape') delete renaming[l.id] }} />
          <Bouton compact onclick={() => void rename(l)}>OK</Bouton>
        {:else}
          <span class="vlist-title"><strong>{l.name}</strong><span class="v-note vlist-meta"><Icon name={l.collaborative ? 'gens' : 'cadenas'} size={14} />{l.collaborative ? 'Collaborative' : 'Réservée à son propriétaire'} · {items.length} élément{items.length > 1 ? 's' : ''}</span></span>
          {#if canEditList(l)}<BoutonIcone icone="more" label="Plus d’actions pour la liste {l.name}" titre="Plus d’actions" taille="sm" tailleIcone={16} aria-haspopup="menu" onclick={(e) => menuFrom(e.currentTarget, menuListe(l))} />{/if}
        {/if}
      </header>
      {#if !(l.id in renaming) && (links.length || tunes.length)}
        <div class="vlist-acts">
          {#if links.length}<Bouton variante="rose" compact onclick={() => onwatch(links)} title="La liste devient la file de la séance"><Icon name="tele" size={14} /> Regarder ensemble</Bouton>{/if}
          {#if tunes.length}<Bouton variante="rose" compact onclick={() => onwatch(tunes, 'music')} title="Tout le salon écoute ces titres, dans l’ordre"><Icon name="note" size={14} /> Écouter ensemble</Bouton>{/if}
          {#if tunes.length}
            <Bouton variante="contour" compact onclick={() => void solo.play(items.filter((p) => p.provider === 'ytmusic')).catch(fail)} title="Écouter la liste seul"><Icon name="casque" size={14} /> Écouter seul</Bouton>
            <BoutonIcone icone="shuffle" label="Écouter seul dans le désordre" titre="Mélanger" taille="sm" tailleIcone={16} onclick={() => void solo.play(items.filter((p) => p.provider === 'ytmusic'), { shuffle: true }).catch(fail)} />
          {/if}
          {#if canPlan}<Bouton variante="contour" compact onclick={() => onplan(l.id)}><Icon name="horloge" size={14} /> Planifier</Bouton>{/if}
        </div>
      {/if}
      <ol class="vlist-items">
        {#each items as p, i (p.message_id)}
          <li class="vlist-item">
            <span class="v-mono v-mute vlist-n">{i + 1}</span>
            <span class="v-mono v-mute vsrc-tag">{PROVIDER_LABEL[p.provider] ?? 'Lien'}</span>
            <a class="grow" href={p.url} target="_blank" rel="noopener noreferrer">{p.title || p.url}</a>
            {#if canEditList(l)}
              <BoutonIcone icone="more" label="Plus d’actions pour {p.title || p.url}" titre="Plus d’actions" taille="sm" tailleIcone={16} aria-haspopup="menu" onclick={(e) => menuFrom(e.currentTarget, menuVideo(l, items.map((x) => x.message_id), i))} />
            {/if}
          </li>
        {:else}
          <li class="v-note">Liste vide : ajoute des vidéos depuis leur carte, avec « Ajouter à une liste ».</li>
        {/each}
      </ol>
    </section>
  {:else}
    <EtatVide>Aucune liste. Crée-en une pour rassembler des vidéos et en faire la file d’une séance.</EtatVide>
  {/each}
</div>
