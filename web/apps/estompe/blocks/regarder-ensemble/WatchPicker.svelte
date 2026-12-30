<script lang="ts">
  import { Bouton, Modal, Icon, EtatVide, Etiquette } from '@plbls/ui-svelte'
  import Avatar from '../../components/Avatar.svelte'
  import { api } from '../../lib/api'
  import { app } from '../../lib/store.svelte'
  import { ajouterALaSuite, joinSession, startWatching } from '../videos/seance'
  import { notify } from '../../../../socle/lib/ui'
  import { voice } from '../vocal/voice.svelte'
  import type { SessionKind } from '../../lib/types'
  import SansSalonCinema from './SansSalonCinema.svelte'
  import { peutPiloter, presents, roomKind, situation, type Situation } from './watch'

  let { serverId, links, kind = 'watch', position = 0, onclose }: { serverId?: string; links: string[]; kind?: SessionKind; position?: number; onclose: () => void } = $props()

  const RANG: Record<Situation, number> = { meme: 0, libre: 1, autre: 2 }
  const music = $derived(kind === 'music')
  const connected = $derived(voice.state !== 'idle' ? voice.channelId : null)
  const servers = $derived(serverId ? [serverId] : app.servers.map((s) => s.id))
  const rooms = $derived(servers
    .flatMap((sid) => (app.details[sid]?.channels ?? []).filter((c) => c.kind === roomKind(kind) && app.can(sid, 'connect', c.id)).map((c) => {
      const session = app[kind][c.id]?.state
      return { ...c, sid, session, etat: situation(session, links), gens: (app.voice[c.id] ?? []).filter((p) => !p.user_id.endsWith('#screen')) }
    }))
    .sort((a, b) => +(b.id === connected) - +(a.id === connected) || RANG[a.etat] - RANG[b.etat] || b.gens.length - a.gens.length))
  let busy = $state('')
  let autoTried = false

  async function faire(salon: string, action: () => Promise<void>) {
    busy = salon
    try {
      await action()
      onclose()
    } catch (e) { notify.error(e, music ? 'L’écoute n’a pas pu commencer' : 'La séance n’a pas pu commencer'); busy = '' }
  }
  const lancer = (r: { id: string; sid: string }) => faire(r.id, async () => {
    await startWatching(r.sid, r.id, links, kind)
    if (position > 0) await api.watchAction(r.id, 'seek', { position }, kind)
  })
  const rejoindre = (r: { id: string; sid: string }) => faire(r.id, () => joinSession(r.sid, r.id, kind))
  const ajouter = (r: { id: string; sid: string }) => faire(r.id, () => ajouterALaSuite(r.sid, r.id, links, kind))

  $effect(() => {
    const ici = rooms.find((r) => r.id === connected)
    if (!ici || busy || autoTried) return
    autoTried = true
    if (ici.etat === 'meme') void rejoindre(ici)
    else if (peutPiloter(ici.session, app.meId)) void lancer(ici)
  })
</script>

<Modal title={music ? 'Écouter ensemble' : 'Regarder ensemble'} {onclose}>
  {#if rooms.some((r) => r.id !== connected)}<p class="wp-intro">Tu entres micro coupé : personne ne t’entend tant que tu ne l’actives pas.</p>{/if}
  <ul class="wp-list">
    {#each rooms as r, i (r.id)}
      {@const ici = r.id === connected}
      <li class="wp-room" class:here={ici}>
        <Icon name={kind === 'cinema' ? 'film' : 'vol'} size={22} />
        <span class="wp-name">
          <strong class="v-ell">{r.name}</strong>
          {#if !serverId}<span class="wp-sub v-ell">{app.servers.find((x) => x.id === r.sid)?.name}</span>{/if}
          <span class="wp-sub">{presents(r.gens.filter((p) => p.user_id !== app.meId).map((p) => p.pseudo))}</span>
          {#if r.session}<span class="wp-sub">En cours : {r.session.meta?.title || (music ? 'une écoute' : 'une vidéo')}</span>{/if}
        </span>
        {#if ici}<Etiquette ton="rose">Tu y es</Etiquette>{/if}
        {#if r.gens.length}
          <span class="wp-people" aria-hidden="true">
            {#each r.gens.slice(0, 3) as p (p.user_id)}<Avatar pseudo={p.pseudo} userId={p.user_id} serverId={r.sid} size="sm" />{/each}
          </span>
        {/if}
        <span class="wp-actions">
          {#if r.etat === 'libre'}
            <Bouton variante={i ? 'contour' : 'rose'} occupe={busy === r.id} disabled={!!busy} onclick={() => void lancer(r)}>{ici ? 'Lancer ici' : 'Rejoindre micro coupé'}</Bouton>
          {:else}
            <Bouton variante={i ? 'contour' : 'rose'} occupe={busy === r.id} disabled={!!busy} onclick={() => void rejoindre(r)}>{music ? 'Rejoindre l’écoute' : 'Rejoindre la séance'}</Bouton>
            {#if r.etat === 'autre'}<Bouton variante="contour" disabled={!!busy} onclick={() => void ajouter(r)}>Ajouter à la suite</Bouton>{/if}
          {/if}
        </span>
      </li>
    {:else}
      <li>
        {#if kind === 'cinema'}<SansSalonCinema {servers} oncree={(r) => void lancer(r)} />
        {:else}<EtatVide>{serverId ? 'Aucun salon vocal disponible sur ce serveur.' : 'Aucun salon vocal disponible.'}</EtatVide>{/if}
      </li>
    {/each}
  </ul>
</Modal>

<style>
  .wp-intro { margin: 0 0 12px; color: var(--encre-2); font-size: 14px; }
  .wp-list { display: grid; gap: 6px; margin: 0; padding: 0; list-style: none; }
  .wp-room { display: flex; flex-wrap: wrap; align-items: center; gap: 12px; min-height: 56px; padding: 12px; border-radius: var(--r); background: var(--papier-2); }
  .wp-room > :global(.icon) { flex: none; color: var(--gris); }
  .wp-room.here { background: var(--rose-doux); }
  .wp-name { display: flex; flex-direction: column; flex: 1 1 140px; min-width: 0; }
  .wp-sub { font-size: 13px; color: var(--encre-2); overflow-wrap: anywhere; }
  .wp-people { display: inline-flex; align-items: center; gap: 2px; flex: none; }
  .wp-actions { display: flex; flex-wrap: wrap; gap: 8px; margin-left: auto; }
  @media (max-width: 560px) { .wp-actions { flex: 1 1 100%; } .wp-actions > :global(*) { flex: 1 1 auto; min-height: 44px; } }
</style>
