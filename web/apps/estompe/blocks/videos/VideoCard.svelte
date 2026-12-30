<script lang="ts">
  import { confirmer, Icon, menuFrom, BoutonIcone, Bouton, pluriel, type MenuItem } from '@plbls/ui-svelte'
  import { api } from '../../lib/api'
  import { app } from '../../lib/store.svelte'
  import { notify } from '../../../../socle/lib/ui'
  import { PROVIDER_LABEL } from '../../../../socle/lecture/providers'
  import { lecteurIntegre, playable, playLink, videoTitle } from './videos'
  import { videos } from './videos.svelte'
  import { hrefs } from '../../../../socle/lib/route.svelte'
  import { voice } from '../vocal/voice.svelte'
  import { solo } from './solo.svelte'
  import type { SessionKind, VideoList, VideoPost } from '../../lib/types'

  let { post, channelId, serverId, lists, compact = false, onwatch }: {
    post: VideoPost; channelId: string; serverId: string; lists: VideoList[]; compact?: boolean; onwatch: (p: VideoPost) => void
  } = $props()

  const fail = (e: unknown) => notify.error(e, 'Action impossible')
  const mine = $derived(post.author.id === app.meId)
  const canOrganize = $derived(app.can(serverId, 'organize_watch', channelId) || app.can(serverId, 'manage_messages', channelId))
  const canRemove = $derived(mine || app.can(serverId, 'manage_messages', channelId))
  const canList = $derived(app.can(serverId, 'send_messages', channelId))
  const music = $derived(post.provider === 'ytmusic')
  const verb = $derived(music ? 'Écouter ensemble' : 'Regarder ensemble')
  // dans un salon vocal où une séance est en cours : on peut y ajouter ce titre
  const kind = $derived<SessionKind>(music ? 'music' : 'watch')
  const session = $derived(voice.state !== 'idle' && voice.channelId && app[kind][voice.channelId] ? voice.channelId : '')

  const enLecture = $derived(videos.enLecture === post.message_id)
  const integre = $derived(lecteurIntegre(post))
  $effect(() => {
    const id = post.message_id
    return () => { if (videos.enLecture === id) videos.enLecture = '' }
  })
  function lire() {
    if (music) void solo.play([post]).catch(fail)
    else videos.enLecture = post.message_id
  }

  let thumb = $state('')
  let box = $state<HTMLElement>()
  $effect(() => {
    if (!post.has_thumb || !box) return
    const id = post.message_id
    const io = new IntersectionObserver((es) => {
      if (!es.some((e) => e.isIntersecting)) return
      io.disconnect()
      api.videoThumb(channelId, id).then((r) => (thumb = r.thumb)).catch(() => {})
    })
    io.observe(box)
    return () => io.disconnect()
  })

  async function like() {
    const had = post.liked
    videos.reaction(post.message_id, '👍', !had, true)
    try { await (had ? api.unreact(post.message_id, '👍') : api.react(post.message_id, '👍')) } catch (e) { videos.reaction(post.message_id, '👍', had, true); fail(e) }
  }

  async function supprimer() {
    if (!(await confirmer({ titre: music ? 'Supprimer ce morceau ?' : 'Supprimer cette vidéo ?', message: `« ${videoTitle(post)} » disparaîtra du salon et de ses listes, pour tout le monde.`, action: 'Supprimer', destructif: true }))) return
    await api.deleteMessage(post.message_id).catch((e) => notify.error(e, 'Suppression impossible'))
  }

  async function toggleList(l: VideoList) {
    const ids = l.items.includes(post.message_id) ? l.items.filter((i) => i !== post.message_id) : [...l.items, post.message_id]
    try { await api.videoListItems(channelId, l.id, ids) } catch (e) { fail(e) }
  }
  const editable = $derived(lists.filter((l) => l.collaborative || l.created_by === app.meId || app.can(serverId, 'manage_messages', channelId)))
  const actions = (): MenuItem[] => [
    ...(canList ? [{ label: 'Ajouter à une liste', suite: (): MenuItem[] => editable.length
      ? editable.map((l) => ({ label: l.name, checked: l.items.includes(post.message_id), run: () => void toggleList(l) }))
      : [{ label: 'Aucune liste : crée-en une dans l’onglet Listes', run: () => {} }] }] : []),
    ...(canOrganize ? [{ label: post.watched_at ? (music ? 'Marquer comme non écouté' : 'Marquer comme non vue') : (music ? 'Marquer comme écouté' : 'Marquer comme vue'), run: () => void api.videoWatched(channelId, post.message_id, !post.watched_at).catch(fail) }] : []),
    ...(canRemove ? [{ label: music ? 'Supprimer le morceau' : 'Supprimer la vidéo', danger: true, run: () => void supprimer() }] : []),
  ]
</script>

<article class="vcard" class:seen={!!post.watched_at} class:compact class:lit={enLecture}>
  <div class="vthumb" class:music bind:this={box}>
    {#if thumb}<img src={thumb} alt="" loading="lazy" />{:else}<span class="vthumb-ph" aria-hidden="true"><Icon name={music ? 'note' : 'video'} size={28} /></span>{/if}
    {#if enLecture}
      {#if integre}<iframe class="vlecteur" src={integre} title={videoTitle(post)} allow="autoplay; encrypted-media; picture-in-picture; fullscreen" allowfullscreen referrerpolicy="strict-origin-when-cross-origin"></iframe>
      {:else}
        <!-- svelte-ignore a11y_media_has_caption -->
        <video class="vlecteur" src={post.ref} controls autoplay playsinline onerror={() => { videos.enLecture = ''; notify.error(null, 'Cette vidéo ne peut pas être lue ici') }}></video>
      {/if}
    {:else}
    {#if playable(post)}<button class="vplay" onclick={lire} aria-label={music ? 'Écouter seul' : 'Regarder seul'} title={music ? 'Écouter seul' : 'Regarder seul, ici'}><span class="vplay-ic" aria-hidden="true"><Icon name="lecture" size={20} /></span></button>{/if}
    <span class="vsrc v-tag">{PROVIDER_LABEL[post.provider] ?? 'Lien'}</span>
    {#if post.watched_at}<span class="vseen v-tag ok"><Icon name="ok" size={12} /> {music ? 'Écouté' : 'Vue'}</span>{/if}
    {/if}
  </div>
  <div class="vbody">
    <a class="vtitle" href={post.url} target="_blank" rel="noopener noreferrer" title={videoTitle(post)}>{videoTitle(post)}</a>
    <div class="v-note v-ell">{post.site ? `${post.site} · ` : ''}{app.nomDe(post.author.id, post.author.pseudo, serverId)}</div>
    <div class="vbtns row">
    {#if playable(post)}<Bouton variante="rose" compact onclick={() => onwatch(post)} title="{verb} dans un salon vocal"><Icon name={music ? 'note' : 'tele'} size={14} /> {verb}</Bouton>{/if}
    {#if music}
      <Bouton variante="contour" compact onclick={() => void solo.play([post]).catch(fail)} title="Écouter seul"><Icon name="casque" size={14} /> Écouter</Bouton>
      {#if solo.current}<Bouton variante="contour" compact onclick={() => void solo.play([post], { append: true }).catch(fail)}><Icon name="plus" size={14} /> À ma file</Bouton>{/if}
    {/if}
    </div>
    {#if playable(post) && session}<Bouton variante="contour" compact class="vwatch" onclick={() => void api.watchEnqueue(session, playLink(post), kind).catch(fail)}><Icon name="plus" size={14} /> Ajouter à la file</Bouton>{/if}
    <div class="vacts row">
      <button class="v-ib sm" class:on={post.liked} aria-pressed={post.liked} onclick={() => void like()} aria-label="J’aime" title="J’aime"><span aria-hidden="true">👍</span><span class="v-mono">{post.reactions || ''}</span></button>
      {#if post.replies}<a class="vreplies" href="{hrefs.channel(serverId, channelId)}/{post.message_id}">{pluriel(post.replies, 'réponse')}</a>{/if}
      <span class="grow"></span>
      {#if canList || canOrganize || canRemove}<BoutonIcone icone="more" label="Plus d’actions pour {videoTitle(post)}" titre="Plus d’actions" taille="sm" tailleIcone={16} onclick={(e) => menuFrom(e.currentTarget, actions())} aria-haspopup="menu" />{/if}
    </div>
  </div>
</article>
