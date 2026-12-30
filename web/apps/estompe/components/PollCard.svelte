<script lang="ts">
  import { Icon, confirmer, BoutonIcone, Etiquette } from '@plbls/ui-svelte'
  import { app } from '../lib/store.svelte'
  import { api } from '../lib/api'
  import { notify } from '../../../socle/lib/ui'
  import RoleBadge from './RoleBadge.svelte'
  import { timeOf, isBot } from '../../../socle/lib/format'
  import { pollTotal, pollWinners, remaining } from '../lib/poll'
  import { renderMarkdown } from '../lib/markdown'
  import { emojis } from '../blocks/emojis/emojis.svelte'
  import type { Message } from '../lib/types'

  let { message: m, convKey, pseudos }: { message: Message; convKey: string; pseudos: string[] } = $props()
  const poll = $derived(m.poll!)
  const serveurId = $derived(convKey.startsWith('c:') ? app.channel(convKey.slice(2))?.server.id : undefined)

  // Horloge réveillée à l'échéance du sondage : la carte passe en résultats sans nouveau rendu.
  let now = $state(Date.now())
  $effect(() => {
    const end = poll.closes_at ? new Date(poll.closes_at).getTime() : 0
    if (end <= Date.now()) { now = Date.now(); return }
    const t = setTimeout(() => (now = Date.now()), Math.min(end - Date.now() + 50, 2 ** 31 - 1)) // au-delà de ~24 j, on se réveille et on re-planifie
    return () => clearTimeout(t)
  })
  const closed = $derived(!!poll.closes_at && new Date(poll.closes_at).getTime() <= now)
  const total = $derived(pollTotal(poll.options))
  const winners = $derived(closed ? pollWinners(poll.options) : [])
  const canManage = $derived(poll.created_by.id === app.meId || app.canConv(convKey, 'manage_messages'))

  let voters = $state<Record<string, { id: string; pseudo: string }[]> | null>(null)
  const toggleVoters = () => (voters ? (voters = null) : api.pollVotes(m.id).then((v) => (voters = v), (e) => notify.error(e, 'Votants indisponibles')))
  async function arreter() {
    if (!(await confirmer({ titre: 'Arrêter le vote ?', message: 'Plus personne ne pourra voter. On ne peut pas rouvrir un sondage.', action: 'Arrêter le vote', destructif: true }))) return
    await api.closePoll(m.id).then(() => notify.ok('Vote arrêté.'), (e) => notify.error(e, 'Le vote n’a pas pu être arrêté'))
  }
  async function remove() {
    if (!(await confirmer({ titre: 'Supprimer ce sondage ?', message: 'Le sondage et ses votes seront supprimés pour tout le monde.', action: 'Supprimer', destructif: true }))) return
    await app.deleteMessage(convKey, m.id).catch((e) => notify.error(e, 'Suppression impossible'))
  }
</script>

<section class="poll-card" class:closed aria-label="Sondage">
  <header class="poll-head">
    <span class="poll-by"><Icon name="sondage" size={15} /> Sondage lancé par <span class="poll-author">{app.nomDe(poll.created_by.id, poll.created_by.pseudo, serveurId)}</span>{#if isBot(poll.created_by.id)} <RoleBadge kind="bot" />{/if} · <time datetime={m.created_at}>{timeOf(m.created_at)}</time>{#if closed} <Etiquette>Clos</Etiquette>{/if}</span>
    {#if canManage}
      <span class="poll-tools">
        {#if !closed}<button class="v-btn sm sec" onclick={arreter}>Arrêter le vote</button>{/if}
        <BoutonIcone icone="corbeille" label="Supprimer le sondage" taille="sm" onclick={remove} />
      </span>
    {/if}
  </header>
  <div class="poll-question msg-body">{@html renderMarkdown(m.content, pseudos, emojis.names(), (p) => app.nomDuPseudo(convKey, p))}</div>
  <div class="poll-opts">
    {#each poll.options as o (o.id)}
      {@const pct = total ? Math.round((o.votes / total) * 100) : 0}
      <button class="poll-opt" class:me={o.me} class:win={winners.includes(o.id)} aria-pressed={o.me} disabled={closed}
        onclick={() => app.vote(m, o.id).catch((e) => notify.error(e, 'Vote impossible'))}>
        <span class="poll-bar" style="width: {pct}%"></span>
        <span class="poll-label">{#if o.me}<Icon name="ok" size={15} />{/if}{#if winners.includes(o.id)}<Icon name="trophee" size={15} /><span class="v-sr">Gagnant :</span>{/if}<span class="poll-label-text">{o.label}</span></span><span class="poll-pct">{pct} % · {o.votes}</span>
      </button>
      {#if voters?.[o.id]}<span class="poll-voters">{voters[o.id].map((v) => app.nomDe(v.id, v.pseudo, serveurId)).join(', ')}</span>{/if}
    {/each}
  </div>
  <footer class="poll-foot">
    <span>{total} vote{total > 1 ? 's' : ''} · {poll.multiple ? 'plusieurs réponses possibles' : 'réponse unique'} · {#if !poll.closes_at}sans clôture{:else if closed}<span class="poll-closed">Clos</span>{:else}reste {remaining(new Date(poll.closes_at).getTime(), now)}{/if}</span>
    {#if total}<button class="v-btn sm ghost" onclick={toggleVoters}>{voters ? 'Masquer' : 'Voir'} les votants</button>{/if}
  </footer>
</section>
