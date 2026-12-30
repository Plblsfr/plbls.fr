<script lang="ts">
  import Accessoire from './evenements/Accessoire.svelte'
  import { ctx, Icon, type MenuItem } from '@plbls/ui-svelte'
  import type { Snippet } from 'svelte'
  import { app } from '../../../apps/estompe/lib/store.svelte'
  import { prefs } from '../../../socle/lib/prefs.svelte'
  import { voice } from '../../../apps/estompe/blocks/vocal/voice.svelte'
  import { router, hrefs } from '../../../socle/lib/route.svelte'
  import { channelKey } from '../../../apps/estompe/lib/types'
  import { badge } from '../../../socle/lib/format'
  import { openSearch } from '../../../apps/estompe/lib/search.svelte'
  import { adjacent, moveServer, orderServers } from '../../../apps/estompe/lib/serverorder'
  import ServerIcon from '../../../apps/estompe/components/ServerIcon.svelte'
  import NouveautesNotice from './nouveautes/NouveautesNotice.svelte'
  import { invitation } from '../../../apps/estompe/lib/invitation.svelte'
  import { choixNotifsServeur } from '../../../apps/estompe/lib/notifs'
  import { quitterServeur } from '../../../apps/estompe/lib/serveurs'
  import { notify } from '../../../socle/lib/ui'
  import { nomService, servicesNav, type ServiceNav } from '../lib/servicesnav'
  import type { ModeNav } from '../../../socle/lib/rail'

  const PRIVES = 'prives'

  let { onadd, onserver, replie = false, onbascule, dock, mode = 'classique', deplie }: {
    onadd: () => void
    onserver: (id: string) => void
    replie?: boolean
    onbascule: () => void
    dock?: Snippet
    mode?: ModeNav | 'tiroir'
    deplie: Snippet<[string | undefined]>
  } = $props()

  const route = $derived(router.page)
  const tiroir = $derived(mode === 'tiroir')
  const arbre = $derived(tiroir || (mode === 'arbre' && !replie))
  const discussions = $derived(app.phase !== 'sections')
  const homeActive = $derived(route.name === 'home' || route.name === 'dm')
  const servers = $derived(orderServers(app.servers, prefs.serverOrder))
  const voiceServer = $derived(voice.channelId ? app.channel(voice.channelId)?.server.id : undefined)

  const dmMentions = $derived(app.mentions.filter((m) => m.dm_id).length)
  const dmUnread = $derived(app.dms.reduce((n, d) => n + (app.unread[`d:${d.id}`] ?? 0), 0))

  const services = $derived(servicesNav(route).filter((s) => s.id !== 'estompe'))

  function serverUnread(id: string): number {
    return (app.details[id]?.channels ?? []).reduce((n, c) => n + (app.unread[channelKey(c.id)] ?? 0), 0)
  }

  let list: HTMLElement
  let fin: HTMLElement
  let suite = $state(false)
  $effect(() => {
    route
    list.querySelector('.active')?.scrollIntoView({ block: 'nearest' })
  })
  $effect(() => {
    if (typeof IntersectionObserver !== 'function') return
    const o = new IntersectionObserver(([e]) => (suite = !e.isIntersecting), { root: list })
    o.observe(fin)
    return () => o.disconnect()
  })

  const alaSouris = typeof matchMedia !== 'function' || !matchMedia('(pointer: coarse)').matches
  let dragged = $state('')
  let over = $state('')
  function deplacer(id: string, to: string) {
    prefs.serverOrder = moveServer(servers.map((s) => s.id), id, to)
    prefs.save()
  }
  function menuServeur(s: { id: string; name: string; owner_id: string }): MenuItem[] {
    const i = servers.findIndex((x) => x.id === s.id)
    const nonLus = (app.details[s.id]?.channels ?? []).map((c) => channelKey(c.id)).filter((k) => app.unread[k] || app.mentionCount(k))
    const echec = (e: unknown) => notify.error(e, 'Action impossible')
    return [
      ...(nonLus.length ? [{ label: 'Marquer comme lu', run: () => nonLus.forEach((k) => app.readConv(k)) }] : []),
      ...(app.can(s.id, 'create_invites') ? [{ label: 'Inviter des gens', run: () => (invitation.sid = s.id) }] : []),
      { label: 'Notifications', suite: () => choixNotifsServeur(s.id, s.name) },
      { label: 'Paramètres du serveur', run: () => onserver(s.id) },
      ...(i > 0 ? [{ label: 'Monter', sep: true, run: () => deplacer(s.id, servers[i - 1].id) }] : []),
      ...(i < servers.length - 1 ? [{ label: 'Descendre', sep: i === 0, run: () => deplacer(s.id, servers[i + 1].id) }] : []),
      ...(s.owner_id === app.meId ? [] : [{ label: 'Quitter le serveur', danger: true, sep: true, run: () => void quitterServeur(s.id, s.name).catch(echec) }]),
    ]
  }
  function drop(to: string) {
    if (dragged && dragged !== to) deplacer(dragged, to)
    dragged = ''
    over = ''
  }

  const current = $derived(route.name === 'channel' ? route.serverId : homeActive ? '' : '\0')
  let ouverts = $state<string[]>([])
  $effect(() => { ouverts = route.name === 'dm' ? [PRIVES] : route.name === 'channel' ? [route.serverId] : [] })
  const basculer = (id: string) => (ouverts = ouverts.includes(id) ? ouverts.filter((o) => o !== id) : [...ouverts, id])
  function step(e: KeyboardEvent) {
    if (!e.ctrlKey || !e.altKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return
    e.preventDefault()
    const next = adjacent(['', ...servers.map((s) => s.id)], current, e.key === 'ArrowUp' ? -1 : 1)
    router.go(next ? hrefs.channel(next) : hrefs.home())
  }
</script>

<svelte:window onkeydown={step} />

{#snippet chevron(id: string, nom: string)}
  {@const ouvert = ouverts.includes(id)}
  <button class="rail-chevron" class:ouvert onclick={() => basculer(id)} aria-expanded={ouvert} aria-label="{ouvert ? 'Replier' : 'Déplier'} {nom}"><Icon name="droite" size={16} /></button>
{/snippet}

{#snippet messages()}
  <div class="rail-ligne">
    <a class="rail-item grow" class:active={homeActive} class:unread={dmUnread > 0 && !homeActive} href={hrefs.home()} title="Messages privés" aria-current={homeActive ? 'page' : undefined}>
      <span class="rail-ico"><Icon name="bulle" size={19} /></span><span class="rail-l grow v-ell">Messages privés</span>
      {#if dmMentions}<span class="pip rail-badge" aria-label="{dmMentions} mentions">{dmMentions}</span>
      {:else if dmUnread}<span class="pip pip-nb rail-badge" aria-label="{dmUnread} nouveaux messages">{badge(dmUnread)}</span>{/if}
    </a>
    {#if arbre}{@render chevron(PRIVES, 'les messages privés')}{/if}
  </div>
  {#if arbre && ouverts.includes(PRIVES)}<div class="rail-deplie">{@render deplie('')}</div>{/if}
{/snippet}

{#snippet service(s: ServiceNav)}
  <a class="rail-item rail-app" class:active={s.actif} href={s.href} target={s.externe ? '_blank' : undefined} title={s.titre} aria-label={nomService(s)} aria-current={s.actif ? 'page' : undefined}>
    <span class="rail-ico"><Icon name={s.icon} size={19} /></span><span class="rail-l grow v-ell">{s.label}{#if s.quoi}{' '}<span class="rail-quoi">{s.quoi}</span>{/if}</span>
    {#if s.nombre}<span class="pip rail-badge" aria-hidden="true">{badge(s.nombre)}</span>{:else if s.pastille}<span class="sab-pip rail-point"></span>{/if}
  </a>
{/snippet}

<nav class="rail" class:replie class:tiroir class:arbre={arbre && !tiroir} class:espaces={mode === 'espaces'} aria-label="Navigation principale">
  {#if !tiroir}
    <div class="rail-tete">
      <span class="rail-logo" aria-hidden="true"><Icon name="plbls" size={28} /><Accessoire /></span>
      <span class="rail-nom rail-l">Plbls</span>
      <button class="rail-bascule" onclick={onbascule} aria-expanded={!replie} aria-label={replie ? 'Déplier le menu' : 'Replier le menu'} title={replie ? 'Déplier le menu' : 'Replier le menu'}><Icon name="panneau" size={18} /></button>
    </div>
    <button class="rail-cherche" onclick={openSearch} title="Rechercher (Ctrl+K)" aria-keyshortcuts="Control+K"><Icon name="cherche" size={18} /><span class="rail-l grow">Rechercher</span><kbd class="rail-l" aria-hidden="true">Ctrl K</kbd></button>
  {/if}
  <div class="rail-list" class:suite bind:this={list}>
    {#if arbre}
      {#if services.length}
        <p class="rail-titre">Services</p>
        <div class="rail-grille">
          {#each services as s (s.id)}
            <a class="rail-tuile" class:active={s.actif} href={s.href} target={s.externe ? '_blank' : undefined} title={tiroir ? undefined : s.titre} aria-label={nomService(s)} aria-current={s.actif ? 'page' : undefined}>
              <span class="app-pastille"><Icon name={s.icon} size={24} /></span><span class="v-ell">{s.label}</span>
              {#if tiroir && s.quoi}<span class="rail-tuile-quoi v-ell">{s.quoi}</span>{/if}
              {#if s.nombre}<span class="pip rail-badge" aria-hidden="true">{badge(s.nombre)}</span>{:else if s.pastille}<span class="sab-pip rail-point"></span>{/if}
            </a>
          {/each}
        </div>
        {#if services.some((s) => s.actif)}<div class="rail-deplie">{@render deplie(undefined)}</div>{/if}
      {/if}
      {#if discussions}
        <p class="rail-titre">Discussions</p>
        {@render messages()}
      {/if}
    {:else if mode === 'espaces'}
      <p class="rail-titre">Discussions</p>
      {@render messages()}
    {:else}
      <p class="rail-titre">Services</p>
      {#if discussions}{@render messages()}
      {:else}<a class="rail-item" class:active={homeActive} href={hrefs.home()} title="Accueil" aria-current={homeActive ? 'page' : undefined}><span class="rail-ico"><Icon name="maison" size={19} /></span><span class="rail-l grow v-ell">Accueil</span></a>{/if}
      {#each services as s (s.id)}{@render service(s)}{/each}
      {#if discussions}<p class="rail-titre">Serveurs</p>{/if}
    {/if}
    {#if discussions}
      {#each servers as s (s.id)}
        {@const m = app.serverMentionCount(s.id)}
        {@const u = serverUnread(s.id)}
        {@const active = route.name === 'channel' && route.serverId === s.id}
        <div class="rail-ligne">
          <a class="rail-item rail-srv grow" class:active class:unread={u > 0 && !active} class:dragging={dragged === s.id} class:over={over === s.id} href={hrefs.channel(s.id)} title={s.name} aria-current={active ? 'page' : undefined}
            draggable={alaSouris} use:ctx={() => menuServeur(s)} ondragstart={(e) => { dragged = s.id; e.dataTransfer?.setData('text/plain', s.name) }} ondragend={() => { dragged = ''; over = '' }}
            ondragover={(e) => { if (dragged && dragged !== s.id) { e.preventDefault(); over = s.id } }} ondragleave={() => { if (over === s.id) over = '' }} ondrop={(e) => { e.preventDefault(); drop(s.id) }}>
            <span class="rail-ico"><ServerIcon server={s} /></span><span class="rail-l grow v-ell">{s.name}</span>
            {#if voiceServer === s.id}<span class="rail-voice" role="img" aria-label="Connecté en vocal" title="Connecté en vocal"><Icon name="onde" size={12} /></span>{/if}
            {#if m}<span class="pip rail-badge" aria-label="{m} mentions">{m}</span>
            {:else if u && !active}<span class="rail-point rail-nonlu" role="img" aria-label="Nouveaux messages"></span>{/if}
          </a>
          {#if arbre}{@render chevron(s.id, s.name)}{/if}
        </div>
        {#if arbre && ouverts.includes(s.id)}<div class="rail-deplie">{@render deplie(s.id)}</div>{/if}
      {/each}
      <button class="rail-item rail-add" onclick={onadd} title="Créer ou rejoindre un serveur" aria-label="Créer ou rejoindre un serveur"><span class="rail-ico"><Icon name="plus" size={16} /></span><span class="rail-l v-ell">Créer ou rejoindre</span></button>
    {/if}
    {#if tiroir}<NouveautesNotice />{/if}
    <div class="rail-fin" bind:this={fin}></div>
  </div>
  {#if dock}<div class="rail-dock" class:side--integre={!tiroir}>{@render dock()}</div>{/if}
</nav>

<style>
  .rail { --rail-doux: color-mix(in srgb, var(--dock-texte) 68%, var(--dock-fond)); --rail-survol: color-mix(in srgb, var(--dock-texte) 9%, transparent); flex: none; width: var(--rail-l, 248px); display: flex; flex-direction: column; gap: 2px; min-height: 0; padding: 14px 10px var(--espace-2); box-sizing: border-box; background: var(--dock-fond); color: var(--dock-texte); box-shadow: inset -1px 0 0 var(--dock-trait); }
  .rail-tete { display: flex; align-items: center; gap: 10px; min-height: 40px; padding-left: 4px; }
  .rail-logo { position: relative; display: grid; place-items: center; flex: none; width: 34px; height: 34px; border-radius: var(--r-s); background: var(--rose); color: var(--encre); font-family: var(--f-titre); font-weight: 800; font-size: 18px; line-height: 1; }
  .rail-logo { --logo-corps: #3a3550; background: #f6c6d6; }
  .rail-nom { flex: 1; min-width: 0; font-family: var(--f-titre); font-size: 17px; font-weight: 700; letter-spacing: -0.03em; }
  .rail-bascule { display: grid; place-items: center; flex: none; width: max(34px, var(--cible)); height: max(34px, var(--cible)); padding: 0; border: 0; border-radius: var(--r-s); background: transparent; color: var(--rail-doux); cursor: pointer; }
  .rail-cherche { display: flex; align-items: center; gap: 8px; min-height: max(38px, var(--cible)); margin: 8px 0 4px; padding: 0 10px; border: 0; border-radius: var(--r-s); background: var(--rail-survol); color: var(--rail-doux); font: inherit; font-size: 14px; text-align: left; cursor: pointer; }
  .rail-cherche kbd { font-family: var(--f-mono); font-size: var(--t-min); background: transparent; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--dock-texte) 30%, transparent); }
  .rail-list { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 2px; overflow-y: auto; scrollbar-width: thin; scrollbar-color: transparent transparent; }
  .rail-list:hover { scrollbar-color: color-mix(in srgb, var(--dock-texte) 34%, transparent) transparent; }
  .rail-list.suite { mask-image: linear-gradient(to bottom, #000 calc(100% - 44px), transparent); }
  .rail-fin { flex: none; height: 1px; }
  .rail-ligne { flex: none; display: flex; align-items: center; min-width: 0; }
  .rail-ligne > .rail-item { flex: 1; min-width: 0; }
  .rail-titre { margin: 14px 10px 4px; font-family: var(--f-mono); font-size: var(--t-min); font-weight: 500; letter-spacing: 0.08em; text-transform: uppercase; color: var(--rail-doux); }
  .rail-item { position: relative; flex: none; display: flex; align-items: center; gap: 10px; min-height: max(38px, var(--cible)); padding: 0 10px; border: 0; border-radius: var(--r-s); background: transparent; color: var(--rail-doux); font: inherit; font-size: 14.5px; text-align: left; text-decoration: none; cursor: pointer; transition: background var(--d) var(--sortie), color var(--d) var(--sortie); }
  .rail-item:hover, .rail-bascule:hover, .rail-cherche:hover { background: var(--rail-survol); color: var(--dock-texte); }
  .rail-item:focus-visible, .rail-bascule:focus-visible, .rail-cherche:focus-visible { outline: 2px solid var(--rose-fonce); outline-offset: -2px; }
  .rail-item.active { background: var(--rose); color: var(--encre); font-weight: 600; }
  .rail-srv.active { background: var(--rail-survol); color: var(--dock-texte); }
  .rail-item.unread { color: var(--dock-texte); font-weight: 600; }
  .rail-item.dragging { opacity: 0.4; }
  .rail-item.over { box-shadow: inset 0 3px 0 var(--rose-fonce); }
  .rail-ico { position: relative; display: grid; place-items: center; flex: none; width: 22px; height: 22px; }
  .rail-srv .rail-ico { width: 28px; height: 28px; margin-left: -4px; }
  .rail-ico :global(.sv-icon) { width: 100%; height: 100%; border-radius: 9px; font-family: var(--f-titre); font-weight: 800; font-size: var(--t-min); }
  .rail-add { color: var(--rail-doux); font-size: 14px; }
  .rail-add .rail-ico { width: 28px; height: 28px; margin-left: -4px; border-radius: 9px; box-shadow: inset 0 0 0 1.5px color-mix(in srgb, var(--dock-texte) 24%, transparent); }
  .rail .pip { background: var(--rose-fonce); color: var(--sur-rose-fonce); }
  .rail-point { flex: none; width: 8px; height: 8px; border-radius: 50%; background: var(--rose-fonce); }
  .rail-nonlu { background: var(--dock-texte); }
  .rail-voice { display: grid; place-items: center; flex: none; width: 20px; height: 20px; border-radius: 7px; background: var(--rose); color: var(--encre); }
  .rail-dock { flex: none; margin: 0 -10px; color: var(--encre); }
  .rail-dock :global(.dock-w) { padding-left: 0; padding-right: 0; margin: 0 var(--espace-2); }

  .tiroir { padding: 0 10px; }
  .arbre { --rail-l: 288px; }
  .arbre .rail-grille { grid-template-columns: repeat(4, minmax(0, 1fr)); }
  .rail-grille + .rail-deplie { margin-top: 8px; }
  .arbre .rail-chevron { width: max(38px, var(--cible)); height: max(38px, var(--cible)); }
  .tiroir .rail-titre { margin-top: 10px; }
  .espaces .rail-logo, .espaces .rail-nom, .espaces .rail-cherche { display: none; }
  .espaces .rail-tete { justify-content: flex-end; }
  .rail-grille { display: grid; grid-template-columns: repeat(auto-fill, minmax(max(70px, 22%), 1fr)); gap: 4px; flex: none; }
  .rail-tuile { position: relative; display: flex; flex-direction: column; align-items: center; gap: 1px; min-width: 0; min-height: 56px; padding: 6px 2px 5px; box-sizing: border-box; border-radius: var(--r-s); background: color-mix(in srgb, var(--dock-texte) 5%, transparent); color: var(--dock-texte); font-size: var(--t-min); line-height: 1.3; text-decoration: none; transition: background var(--d) var(--sortie), color var(--d) var(--sortie); }
  .rail-tuile > .v-ell { max-width: 100%; }
  .rail-tuile-quoi { color: var(--rail-doux); }
  .rail-tuile.active .rail-tuile-quoi { color: inherit; font-weight: 400; }
  .rail-quoi { margin-left: 4px; font-size: 14px; font-weight: 400; color: var(--rail-doux); }
  .rail-item.active .rail-quoi { color: inherit; }
  .rail-tuile:hover { background: var(--rail-survol); color: var(--dock-texte); }
  .rail-tuile:focus-visible { outline: 2px solid var(--rose-fonce); outline-offset: -2px; }
  .rail-tuile.active { background: var(--rose); color: var(--encre); font-weight: 600; }
  .app-pastille { --logo-corps: #3a3550; display: grid; place-items: center; flex: none; width: 30px; height: 30px; margin-bottom: 3px; border-radius: 9px; background: #fde8ef; color: #3a3550; }
  .rail-tuile.active .app-pastille, .rail-app.active .rail-ico { background: #fff; }
  .rail-app .rail-ico { --logo-corps: #3a3550; width: 24px; height: 24px; margin-left: -1px; border-radius: 7px; background: #fde8ef; color: #3a3550; }
  .rail-app .rail-ico :global(svg) { width: 20px; height: 20px; }
  .rail-tuile .rail-point { position: absolute; top: 6px; right: 6px; }
  .rail-tuile .rail-badge { position: absolute; top: 3px; right: 3px; }
  .rail-chevron { display: grid; place-items: center; flex: none; width: 44px; height: 44px; padding: 0; border: 0; border-radius: var(--r-s); background: transparent; color: var(--rail-doux); cursor: pointer; }
  .rail-chevron:hover { background: var(--rail-survol); color: var(--dock-texte); }
  .rail-chevron:focus-visible { outline: 2px solid var(--rose-fonce); outline-offset: -2px; }
  .rail-chevron :global(svg) { transition: transform var(--d) var(--sortie); }
  .rail-chevron.ouvert :global(svg) { transform: rotate(90deg); }
  .rail-deplie { flex: none; margin: 2px 0 6px 18px; padding-left: 8px; box-shadow: inset 1.5px 0 0 color-mix(in srgb, var(--dock-texte) 14%, transparent); }

  .replie { --rail-l: 68px; align-items: center; padding-left: 0; padding-right: 0; }
  .replie .rail-l { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  .replie .rail-tete { flex-direction: column; gap: 6px; padding: 0; }
  .replie .rail-cherche { justify-content: center; width: 44px; padding: 0; }
  .replie .rail-list { align-items: center; width: 100%; scrollbar-width: none; }
  .replie .rail-titre { width: 24px; height: 1px; margin: 8px 0; overflow: hidden; background: color-mix(in srgb, var(--dock-texte) 22%, transparent); color: transparent; }
  .replie .rail-item { flex: none; justify-content: center; width: 44px; padding: 0; }
  .replie .rail-srv { height: 44px; }
  .replie .rail-srv .rail-ico, .replie .rail-add .rail-ico { width: 40px; height: 40px; margin: 0; }
  .replie .rail-app .rail-ico { width: 30px; height: 30px; margin: 0; border-radius: 9px; }
  .replie .rail-app .rail-ico :global(svg) { width: 24px; height: 24px; }
  .replie .rail-ico :global(.sv-icon) { border-radius: var(--r-s); font-size: 13px; }
  .replie .rail-srv.active { background: transparent; }
  .replie .rail-srv.active .rail-ico { border-radius: var(--r-s); box-shadow: 0 0 0 2px var(--dock-fond), 0 0 0 4px var(--rose); }
  .replie .rail-badge { position: absolute; top: -2px; right: -4px; box-shadow: 0 0 0 2px var(--dock-fond); }
  .replie .rail-point { position: absolute; top: 4px; right: 4px; box-shadow: 0 0 0 2px var(--dock-fond); }
  .replie .rail-voice { position: absolute; right: -4px; bottom: -2px; box-shadow: 0 0 0 2px var(--dock-fond); }
  .replie .rail-dock { width: 100%; margin: 0; }
</style>
