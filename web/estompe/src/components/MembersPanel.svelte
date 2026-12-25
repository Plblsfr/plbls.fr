<script lang="ts">
  import { Icon, BoutonIcone, ChampRecherche, ctx, type MenuItem } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import RoleBadge from './RoleBadge.svelte'
  import BadgeInline from '../blocks/badges/BadgeInline.svelte'
  import { formatVoiceTotal, isBot } from '../lib/format'
  import { app } from '../lib/store.svelte'
  import { api } from '../lib/api'
  import { router, hrefs } from '../lib/route.svelte'
  import { notify } from '../lib/ui'
  import { isVoiceKind, type ServerDetail } from '../lib/types'
  import Avatar from './Avatar.svelte'
  import { openProfile } from '../lib/profile.svelte'
  import { couleurLisible, groupesMembres, isTimedOut, nameColor, shownName } from '../lib/roles'
  import { moderationActions } from '../lib/moderation.svelte'
  import { voice } from '../blocks/vocal/voice.svelte'

  let { detail, convKey = null }: { detail: ServerDetail; convKey?: string | null } = $props()
  let filtre = $state('')
  let choisi = $state<string | null>(null)
  let now = $state(Date.now())
  onMount(() => { const t = setInterval(() => (now = Date.now()), 10_000); return () => clearInterval(t) })

  const enLigne = (id: string) => app.presenceOf(id) !== 'off'
  const sorted = $derived(
    detail.members.toSorted((a, b) => Number(enLigne(b.id)) - Number(enLigne(a.id)) || a.pseudo.localeCompare(b.pseudo, 'fr', { sensitivity: 'base' })),
  )
  const cherche = $derived(filtre.trim().toLocaleLowerCase('fr'))
  const visibles = $derived(cherche ? sorted.filter((m) => `${m.pseudo} ${m.nickname ?? ''}`.toLocaleLowerCase('fr').includes(cherche)) : sorted)
  const vocal = $derived(detail.channels.filter((c) => isVoiceKind(c.kind)))
  const groupes = $derived(groupesMembres(detail, visibles, vocal, app.voice, enLigne))
  const peutMentionner = $derived(!!convKey && app.canConv(convKey, 'send_messages'))

  async function message(pseudo: string, id: string) {
    if (id === app.meId) return
    try {
      const dm = await api.openDM(pseudo)
      app.addDm(dm)
      router.go(hrefs.dm(dm.id))
    } catch (e) {
      notify.error(e, 'Impossible d\'ouvrir la conversation')
    }
  }

  function mentionner(pseudo: string) {
    if (convKey) app.mentionDemandee = { key: convKey, pseudo }
  }

  const copy = (text: string) => navigator.clipboard.writeText(text).catch((e) => notify.error(e, 'Copie impossible'))
  const menu = (m: { id: string; pseudo: string }): MenuItem[] => [
    { label: 'Voir le profil', run: () => openProfile(m.id, detail.server.id) },
    ...(m.id === app.meId ? [] : [{ label: 'Écrire un message', run: () => void message(m.pseudo, m.id) }]),
    ...(peutMentionner && m.id !== app.meId ? [{ label: 'Mentionner', run: () => mentionner(m.pseudo) }] : []),
    { label: 'Copier le pseudo', run: () => void copy(m.pseudo) },
    ...(app.can(detail.server.id, 'manage_roles') ? [{ label: 'Gérer les rôles', run: () => openProfile(m.id, detail.server.id) }] : []),
    ...moderationActions(detail, m.id),
  ]
</script>

<section class="membres" aria-label="Membres">
  <ChampRecherche bind:valeur={filtre} label="Chercher un membre" placeholder="Chercher un membre" class="membres-cherche" />
  {#each groupes as g (g.id)}
    <div class="side-title membres-titre" style:color={couleurLisible(g.couleur)}>{g.titre} · {g.membres.length}</div>
    {#each g.membres as m (m.id)}
      {@const sel = choisi === m.id}
      {@const temps = app.voiceStats[detail.server.id]?.[m.id] ?? 0}
      <div class="membre" class:sel class:off={g.horsLigne} use:ctx={() => menu(m)}>
        <button class="membre-id" aria-pressed={sel} onclick={() => (choisi = sel ? null : m.id)} title={sel ? undefined : `Actions pour ${m.pseudo}`}>
          <Avatar pseudo={m.pseudo} userId={m.id} serverId={detail.server.id} size="sm" status={app.presenceOf(m.id)} speaking={!!voice.speaking[m.id]} />
          <span class="membre-corps">
            <span class="membre-nom">
              <span class="membre-pseudo v-ell" style:color={g.horsLigne ? undefined : couleurLisible(nameColor(detail, m))} title={m.nickname ? m.pseudo : undefined}>{shownName(m)}</span>
              {#if isTimedOut(m, now)}<span class="membre-ico" role="img" aria-label="Exclu temporairement" title="Exclu temporairement jusqu'à {new Date(m.timeout_until!).toLocaleString('fr-FR')}"><Icon name="lock" size={13} /></span>{/if}
              {#if isBot(m.id)}<RoleBadge kind="bot" />{/if}
              {#if m.id === detail.server.owner_id}<RoleBadge kind="owner" />{/if}
              <BadgeInline userId={m.id} />
            </span>
            {#if app.activityOf(m.id) || app.listeningOf(m.id) || (temps >= 60 && !g.horsLigne)}
              <span class="membre-sous">
                {#if app.activityOf(m.id)}<span class="v-ell" title="Joue à {app.activityOf(m.id)}">🎮 {app.activityOf(m.id)}</span>{/if}
                {#if app.listeningOf(m.id)}<span class="v-ell" title="Écoute {app.listeningOf(m.id)}">🎵 Écoute {app.listeningOf(m.id)}</span>{/if}
                {#if temps >= 60 && !g.horsLigne}<span class="membre-temps" title="Temps passé en vocal sur ce serveur">{formatVoiceTotal(temps)}</span>{/if}
              </span>
            {/if}
          </span>
          {#if g.horsLigne && !sel && temps >= 60}<span class="membre-temps" title="Temps passé en vocal sur ce serveur">{formatVoiceTotal(temps)}</span>{/if}
        </button>
        {#if sel}
          <span class="membre-actions">
            {#if m.id !== app.meId}<BoutonIcone icone="bulle" label="Écrire à {m.pseudo}" taille="sm" class="membre-action" onclick={() => void message(m.pseudo, m.id)} />{/if}
            {#if peutMentionner && m.id !== app.meId}<BoutonIcone icone="arobase" label="Mentionner {m.pseudo}" taille="sm" class="membre-action" onclick={() => mentionner(m.pseudo)} />{/if}
            <BoutonIcone icone="perso" label="Profil de {m.pseudo}" taille="sm" class="membre-action" onclick={() => openProfile(m.id, detail.server.id)} />
          </span>
        {/if}
      </div>
    {/each}
  {:else}
    <p class="membres-vide">Personne ne s'appelle « {filtre.trim()} » ici.</p>
  {/each}
  <p class="membres-astuce"><kbd class="v-kbd">Ctrl .</kbd> ouvre et ferme ce panneau</p>
</section>

<style>
  .membres { display: flex; flex-direction: column; gap: 2px; min-height: 100%; }
  .membres :global(.membres-cherche) { margin-bottom: var(--espace-1); }
  .membres-titre { padding: var(--espace-3) 10px var(--espace-1); }
  .membre { display: flex; align-items: center; gap: var(--espace-1); min-height: 52px; padding: 0 6px 0 0; border-radius: var(--r); transition: background var(--d) var(--sortie); }
  .membre:hover { background: var(--papier-3); }
  .membre.sel { background: var(--rose-doux); }
  .membre-id { display: flex; flex: 1; align-items: center; gap: 10px; min-width: 0; min-height: 52px; padding: 4px 4px 4px 10px; border: 0; border-radius: var(--r); background: transparent; color: var(--encre); font: inherit; text-align: left; cursor: pointer; }
  .membre-id:focus-visible { outline: none; box-shadow: var(--anneau-in); }
  .membre.off .membre-id { color: var(--gris); }
  .membre.off .membre-id :global(.av) { opacity: 0.8; }
  .membre-corps { display: flex; flex: 1; flex-direction: column; min-width: 0; }
  .membre-nom, .membre-sous { display: flex; align-items: center; gap: var(--espace-2); min-width: 0; }
  .membre-pseudo { min-width: 4ch; font-size: 14.5px; font-weight: 700; }
  .membre-ico { display: inline-flex; color: var(--attention); }
  .membre-sous { font-size: 12px; line-height: 1.3; color: var(--gris); }
  .membre-temps { flex: none; font-family: var(--f-mono); font-size: var(--t-min); color: var(--gris); white-space: nowrap; }
  .membre-actions { display: flex; flex: none; gap: 4px; }
  .membre-actions :global(.membre-action) { background: var(--surface); color: var(--encre); }
  .membre-actions :global(.membre-action:hover:not(:disabled)) { background: var(--rose); }
  .membres-vide { margin: 0; padding: var(--espace-6) var(--espace-3); font-size: 14px; color: var(--gris); text-align: center; }
  .membres-astuce { display: flex; align-items: center; gap: var(--espace-2); margin: auto 0 0; padding: 10px; border-radius: var(--r); background: var(--papier-3); font-size: 14px; color: var(--encre-2); }
  @media (pointer: coarse) { .membres-astuce { display: none; } }
  :global(:root[data-density='compacte']) .membre, :global(:root[data-density='compacte']) .membre-id { min-height: 40px; }
</style>
