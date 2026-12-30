<script lang="ts">
  import { Attente, Segments, confirmer } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { app } from '../lib/store.svelte'
  import { ApiError, api } from '../lib/api'
  import { Lecture } from '../../../socle/lib/lecture.svelte'
  import { notify } from '../../../socle/lib/ui'
  import { PERM_GROUPS } from '../lib/roles'
  import type { Acces, Override, PermKey, ServerDetail } from '../lib/types'
  import SalonPrive from './SalonPrive.svelte'

  let { detail, channelId }: { detail: ServerDetail; channelId: string } = $props()

  const sid = $derived(detail.server.id)
  const roles = $derived(detail.roles ?? [])
  const mine = $derived<PermKey[]>(detail.permissions ?? [])
  const owner = $derived(detail.server.owner_id === app.meId)
  const channel = $derived(detail.channels.find((c) => c.id === channelId))
  // Les permissions du type du salon : texte, vocal, vidéos ou musique (celles du texte, plus l'organisation des séances).
  const TITLES = { text: ['Salons texte'], voice: ['Salons vocaux'], cinema: ['Salons vocaux'], videos: ['Salons texte', 'Vidéos et musique'], music: ['Salons texte', 'Vidéos et musique'] }
  const groups = $derived(PERM_GROUPS.filter((g) => TITLES[channel?.kind ?? 'text'].includes(g.title)))

  const lecture = new Lecture<Override[]>(() => api.channelOverrides(sid, channelId), 'Impossible de lire les permissions de ce salon pour le moment.')
  const prive = new Lecture<Acces | null>(
    () => api.channelAccess(sid, channelId).catch((e) => { if (e instanceof ApiError && e.status === 404) return null; throw e }),
    'Impossible de lire qui voit ce salon pour le moment.',
  )
  const overrides = $derived(lecture.data ?? [])
  // svelte-ignore state_referenced_locally
  let roleId = $state(roles.find((r) => r.is_default)?.id ?? roles[0]?.id ?? '')

  onMount(() => { void lecture.lire(); void prive.lire() })

  const current = $derived(overrides.find((o) => o.role_id === roleId) ?? { role_id: roleId, allow: [], deny: [] })
  type Choix = 'inherit' | 'allow' | 'deny'
  const stateOf = (key: PermKey): Choix => (current.allow.includes(key) ? 'allow' : current.deny.includes(key) ? 'deny' : 'inherit')
  const canSet = (key: PermKey) => owner || mine.includes(key)
  const choix = (key: PermKey) => ([['inherit', 'Comme le serveur'], ['allow', 'Oui'], ['deny', 'Non']] as [Choix, string][]).map(([valeur, label]) => ({ valeur, label, desactive: !canSet(key) }))

  let envoi = Promise.resolve()
  async function reserver(a: Acces) {
    const avant = prive.data
    prive.data = a
    if (avant?.private && !a.private && !(await confirmer({ titre: 'Ouvrir ce salon à tout le monde ?', message: `Tous les membres du serveur pourront voir « ${channel?.name ?? ''} » et ce qui s’y est dit.`, action: 'Ouvrir à tous', destructif: true }))) {
      prive.data = avant
      return
    }
    envoi = envoi.then(async () => {
      try {
        await api.setChannelAccess(sid, channelId, a)
      } catch (e) {
        notify.error(e, 'Accès au salon non modifié')
        await prive.lire()
      }
      await lecture.lire()
    })
  }

  async function set(key: PermKey, value: Choix) {
    if (!lecture.data || value === stateOf(key)) return
    const allow = current.allow.filter((k) => k !== key)
    const deny = current.deny.filter((k) => k !== key)
    if (value === 'allow') allow.push(key)
    if (value === 'deny') deny.push(key)
    try {
      await api.setOverride(sid, channelId, roleId, allow, deny)
    } catch (e) {
      notify.error(e, 'Permission non modifiée')
    }
    await lecture.lire()
    await prive.lire()
  }
</script>

<div class="channel-perms">
  {#if prive.data}
    <SalonPrive serverId={sid} acces={prive.data} onchange={reserver} />
  {:else if prive.erreur}
    <Attente erreur={prive.erreur} reessayer={prive.lire} />
  {/if}
  <details class="cp-plus">
    <summary>Réglages avancés</summary>
    <p class="v-note">« Comme le serveur » garde ce que le rôle peut faire partout. « Oui » et « Non » changent cela pour ce salon seulement.</p>
    <div class="cp-h">
      <label class="v-lbl" for="cp-role-{channelId}">Rôle</label>
      <select id="cp-role-{channelId}" class="plbls-select cp-role" bind:value={roleId}>
        {#each roles as r (r.id)}<option value={r.id}>{r.name}</option>{/each}
      </select>
    </div>
    {#if !lecture.data || lecture.erreur}
      <Attente erreur={lecture.erreur} reessayer={lecture.lire} texte="Lecture des permissions…" />
    {:else}
    {#each groups as g (g.title)}
      {#each g.perms as p (p.key)}
        <div class="cp-row">
          <span class="cp-nom">{p.label}</span>
          <Segments mode="radios" label="{p.label} pour ce rôle" options={choix(p.key)} bind:valeur={() => stateOf(p.key), (v) => void set(p.key, v as Choix)} />
        </div>
      {/each}
    {/each}
    {/if}
  </details>
</div>

<style>
  .channel-perms { display: flex; flex-direction: column; gap: 12px; margin: 4px 0 8px 34px; padding: 14px; border-radius: var(--r); background: var(--papier-2); }
  .cp-plus summary { cursor: pointer; min-height: var(--cible); display: flex; align-items: center; gap: 8px; font-size: 14px; font-weight: 600; }
  .cp-plus summary::before { content: '›'; font-size: 18px; transition: transform 0.15s; }
  .cp-plus[open] summary::before { transform: rotate(90deg); }
  .cp-h { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; padding: 8px 0 6px; }
  .cp-role { width: 220px; max-width: 100%; }
  .cp-row { display: flex; align-items: center; flex-wrap: wrap; gap: 6px 10px; min-height: 44px; padding: 6px 0; box-shadow: 0 1px 0 var(--trait); font-size: 14px; }
  .cp-nom { flex: 1 1 180px; }
  .cp-row :global(.v-seg) { background: var(--papier-3); }
  @media (max-width: 560px) { .channel-perms { margin-left: 0; padding: 10px; } }
</style>
