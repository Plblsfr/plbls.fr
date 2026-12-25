<script lang="ts">
  import Accessoire from './evenements/Accessoire.svelte'
  import { ctx, Icon, type MenuItem } from '@plbls/ui-svelte'
  import type { Snippet } from 'svelte'
  import { app } from '../lib/store.svelte'
  import { prefs } from '../lib/prefs.svelte'
  import { voice } from '../blocks/vocal/voice.svelte'
  import { router, hrefs } from '../lib/route.svelte'
  import { channelKey } from '../lib/types'
  import { badge } from '../lib/format'
  import { openSearch } from '../lib/search.svelte'
  import { adjacent, moveServer, orderServers } from '../lib/serverorder'
  import ServerIcon from './ServerIcon.svelte'
  import { creerLienInvitation, quitterServeur } from '../lib/serveurs'
  import { notify } from '../lib/ui'
  import { nomService, servicesNav, type ServiceNav } from '../lib/servicesnav'
  import { basculerEpingle, servicesDuRail, type ModeNav } from '../lib/rail'

  let { onadd, onserver, replie, onbascule, dock, mode = 'classique', deplie }: { onadd: () => void; onserver: (id: string) => void; replie: boolean; onbascule: () => void; dock?: Snippet; mode?: ModeNav; deplie?: Snippet } = $props()

  const route = $derived(router.current)
  const homeActive = $derived(route.name === 'home' || route.name === 'dm')
  const servers = $derived(orderServers(app.servers, prefs.serverOrder))
  const voiceServer = $derived(voice.channelId ? app.channel(voice.channelId)?.server.id : undefined)

  const dmMentions = $derived(app.mentions.filter((m) => m.dm_id).length)
  const dmUnread = $derived(app.dms.reduce((n, d) => n + (app.unread[`d:${d.id}`] ?? 0), 0))

  type Service = ServiceNav
  const services = $derived(servicesNav(route))

  const grille = $derived(mode === 'arbre' && !replie)
  const duRail = $derived(servicesDuRail(services, prefs.servicesEpingles))
  const sousTitre = (s: Service) => s.titre.split(' · ')[1] ?? ''
  let lanceur = $state<HTMLElement>()
  let lanceurBtn = $state<HTMLElement>()
  function placerLanceur(e: ToggleEvent) {
    if (e.newState !== 'open' || !lanceur || !lanceurBtn) return
    const r = lanceurBtn.getBoundingClientRect()
    lanceur.style.top = `${Math.max(8, Math.min(r.top, innerHeight - lanceur.offsetHeight - 8))}px`
    lanceur.style.left = `${Math.min(r.right + 8, innerWidth - lanceur.offsetWidth - 8)}px`
  }
  function epingler(id: string) {
    prefs.servicesEpingles = basculerEpingle(prefs.servicesEpingles, id)
    prefs.save()
  }

  function serverUnread(id: string): number {
    return (app.details[id]?.channels ?? []).reduce((n, c) => n + (app.unread[channelKey(c.id)] ?? 0), 0)
  }

  let list: HTMLElement
  $effect(() => {
    route
    list.querySelector('.rail-item.active')?.scrollIntoView({ block: 'nearest' })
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
      ...(app.can(s.id, 'create_invites') ? [{ label: 'Copier un lien d’invitation', run: () => void creerLienInvitation(s.id).then((l) => navigator.clipboard.writeText(l)).then(() => notify.ok(`Lien d’invitation à « ${s.name} » copié.`)).catch(echec) }] : []),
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
  let replieArbre = $state('')
  $effect(() => { if (current !== replieArbre) replieArbre = '' })
  function basculerArbre(e: MouseEvent, id: string, active: boolean) {
    if (!grille || !active || !deplie) return
    e.preventDefault()
    replieArbre = replieArbre === id ? '' : id
  }
  function step(e: KeyboardEvent) {
    if (!e.ctrlKey || !e.altKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return
    e.preventDefault()
    const next = adjacent(['', ...servers.map((s) => s.id)], current, e.key === 'ArrowUp' ? -1 : 1)
    router.go(next ? hrefs.channel(next) : hrefs.home())
  }
</script>

<svelte:window onkeydown={step} />

{#snippet messages()}
  <a class="rail-item" class:active={homeActive} class:unread={dmUnread > 0 && !homeActive} href={hrefs.home()} title={replie ? 'Messages privés' : undefined} aria-current={homeActive ? 'page' : undefined}>
    <span class="rail-ico"><Icon name="bulle" size={19} /></span><span class="rail-l grow v-ell">Messages privés</span>
    {#if dmMentions}<span class="pip rail-badge" aria-label="{dmMentions} mentions">{dmMentions}</span>
    {:else if dmUnread}<span class="pip pip-nb rail-badge" aria-label="{dmUnread} nouveaux messages">{badge(dmUnread)}</span>{/if}
  </a>
{/snippet}

{#snippet service(s: Service)}
  <a class="rail-item rail-app" class:active={s.actif} href={s.href} title={replie ? s.titre : undefined} aria-label={nomService(s)} aria-current={s.actif ? 'page' : undefined}>
    <span class="rail-ico"><Icon name={s.icon} size={19} /></span><span class="rail-l grow v-ell">{s.label}</span>
    {#if s.nombre}<span class="pip rail-badge" aria-hidden="true">{badge(s.nombre)}</span>{:else if s.pastille}<span class="sab-pip rail-point"></span>{/if}
  </a>
{/snippet}

<nav class="rail" class:replie class:arbre={grille} class:espaces={mode === 'espaces'} aria-label="Navigation principale">
  <div class="rail-tete">
    <span class="rail-logo" aria-hidden="true"><Icon name="plbls" size={28} /><Accessoire /></span>
    <span class="rail-nom rail-l">Plbls</span>
    <button class="rail-bascule" onclick={onbascule} aria-expanded={!replie} aria-label={replie ? 'Déplier le menu' : 'Replier le menu'} title={replie ? 'Déplier le menu' : 'Replier le menu'}><Icon name="panneau" size={18} /></button>
  </div>
  <button class="rail-cherche" onclick={openSearch} aria-label="Recherche globale" title="Rechercher (Ctrl+K)"><Icon name="cherche" size={18} /><span class="rail-l grow">Rechercher</span><kbd class="rail-l">Ctrl K</kbd></button>
  <div class="rail-list" bind:this={list}>
    {#if mode === 'lanceur'}
      <button class="rail-item" bind:this={lanceurBtn} popovertarget="rail-lanceur" title={replie ? 'Applications' : undefined} aria-label="Applications"><span class="rail-ico"><Icon name="grid" size={19} /></span><span class="rail-l grow v-ell">Applications</span></button>
      {#each duRail as s (s.id)}{@render service(s)}{/each}
      <p class="rail-titre">Discussions</p>
      {@render messages()}
    {:else if mode === 'espaces'}
      <p class="rail-titre">Discussions</p>
      {@render messages()}
    {:else if grille}
      <p class="rail-titre">Applications</p>
      <div class="rail-grille">
        {#each services as s (s.id)}
          <a class="rail-tuile" class:active={s.actif} href={s.href} title={s.titre} aria-label={nomService(s)} aria-current={s.actif ? 'page' : undefined}>
            <span class="app-pastille"><Icon name={s.icon} size={24} /></span><span class="v-ell">{s.label}</span>
            {#if s.nombre}<span class="pip rail-badge" aria-hidden="true">{badge(s.nombre)}</span>{:else if s.pastille}<span class="sab-pip rail-point"></span>{/if}
          </a>
        {/each}
      </div>
      {#if services.some((s) => s.actif && s.id !== 'estompe') && deplie}<div class="rail-deplie">{@render deplie()}</div>{/if}
      <p class="rail-titre">Discussions</p>
      {@render messages()}
      {#if homeActive && deplie}<div class="rail-deplie">{@render deplie()}</div>{/if}
    {:else}
      <p class="rail-titre">Services</p>
      {@render messages()}
      {#each services.filter((s) => s.id !== 'estompe') as s (s.id)}{@render service(s)}{/each}
      <p class="rail-titre">Serveurs</p>
    {/if}
    {#each servers as s (s.id)}
      {@const m = app.serverMentionCount(s.id)}
      {@const u = serverUnread(s.id)}
      {@const active = route.name === 'channel' && route.serverId === s.id}
      {@const ouvert = grille && active && !!deplie && replieArbre !== s.id}
      <a class="rail-item rail-srv" class:active class:unread={u > 0 && !active} class:dragging={dragged === s.id} class:over={over === s.id} href={hrefs.channel(s.id)} title={replie ? s.name : grille && active && deplie ? (ouvert ? 'Replier le serveur' : 'Déplier le serveur') : undefined} aria-current={active ? 'page' : undefined} aria-expanded={grille && active && deplie ? ouvert : undefined}
        onclick={(e) => basculerArbre(e, s.id, active)} draggable={alaSouris} use:ctx={() => menuServeur(s)} ondragstart={(e) => { dragged = s.id; e.dataTransfer?.setData('text/plain', s.name) }} ondragend={() => { dragged = ''; over = '' }}
        ondragover={(e) => { if (dragged && dragged !== s.id) { e.preventDefault(); over = s.id } }} ondragleave={() => { if (over === s.id) over = '' }} ondrop={(e) => { e.preventDefault(); drop(s.id) }}>
        <span class="rail-ico"><ServerIcon server={s} /></span><span class="rail-l grow v-ell">{s.name}</span>
        {#if grille}<span class="rail-chevron" class:ouvert aria-hidden="true"><Icon name="droite" size={14} /></span>{/if}
        {#if voiceServer === s.id}<span class="rail-voice" role="img" aria-label="Connecté en vocal" title="Connecté en vocal"><Icon name="onde" size={12} /></span>{/if}
        {#if m}<span class="pip rail-badge" aria-label="{m} mentions">{m}</span>
        {:else if u && !active}<span class="rail-point rail-nonlu" role="img" aria-label="Nouveaux messages"></span>{/if}
      </a>
      {#if ouvert && deplie}<div class="rail-deplie">{@render deplie()}</div>{/if}
    {/each}
    <button class="rail-item rail-add" onclick={onadd} title={replie ? 'Créer ou rejoindre un serveur' : undefined} aria-label="Créer ou rejoindre un serveur"><span class="rail-ico"><Icon name="plus" size={16} /></span><span class="rail-l v-ell">Créer ou rejoindre</span></button>
  </div>
  {#if dock}<div class="rail-dock">{@render dock()}</div>{/if}
</nav>
{#if mode === 'lanceur'}
  <div class="lanceur" id="rail-lanceur" popover="auto" role="dialog" bind:this={lanceur} onbeforetoggle={placerLanceur} ontoggle={placerLanceur} aria-label="Applications">
    <p class="lanceur-titre">Applications</p>
    <ul class="lanceur-grille">
      {#each services as s (s.id)}
        {@const epingle = prefs.servicesEpingles.includes(s.id)}
        <li class="lanceur-app" class:active={s.actif}>
          <a href={s.href} onclick={() => lanceur?.hidePopover()} aria-label={nomService(s)} aria-current={s.actif ? 'page' : undefined}>
            <span class="lanceur-ico"><Icon name={s.icon} size={22} />{#if s.nombre}<span class="pip rail-badge" aria-hidden="true">{badge(s.nombre)}</span>{:else if s.pastille}<span class="sab-pip rail-point"></span>{/if}</span>
            <strong class="v-ell">{s.label}</strong>
            {#if sousTitre(s)}<span class="lanceur-sous v-ell">{sousTitre(s)}</span>{/if}
          </a>
          <button class="lanceur-epingle" class:on={epingle} onclick={() => epingler(s.id)} aria-pressed={epingle} aria-label={epingle ? `Détacher ${s.label} du menu` : `Épingler ${s.label} dans le menu`} title={epingle ? 'Détacher du menu' : 'Épingler dans le menu'}><Icon name="epingle" size={14} /></button>
        </li>
      {/each}
    </ul>
  </div>
{/if}

<style>
  .rail { --rail-doux: color-mix(in srgb, var(--dock-texte) 68%, var(--dock-fond)); --rail-survol: color-mix(in srgb, var(--dock-texte) 9%, transparent); flex: none; width: var(--rail-l, 248px); display: flex; flex-direction: column; gap: 2px; min-height: 0; padding: 14px 10px var(--espace-2); box-sizing: border-box; background: var(--dock-fond); color: var(--dock-texte); box-shadow: inset -1px 0 0 var(--dock-trait); }
  .rail-tete { display: flex; align-items: center; gap: 10px; min-height: 40px; padding-left: 4px; }
  .rail-logo { position: relative; display: grid; place-items: center; flex: none; width: 34px; height: 34px; border-radius: var(--r-s); background: var(--rose); color: var(--encre); font-family: var(--f-titre); font-weight: 800; font-size: 18px; line-height: 1; }
  .rail-logo { --logo-corps: #3a3550; background: #f6c6d6; }
  .rail-nom { flex: 1; min-width: 0; font-family: var(--f-titre); font-size: 17px; font-weight: 700; letter-spacing: -0.03em; }
  .rail-bascule { display: grid; place-items: center; flex: none; width: 34px; height: 34px; padding: 0; border: 0; border-radius: var(--r-s); background: transparent; color: var(--rail-doux); cursor: pointer; }
  .rail-cherche { display: flex; align-items: center; gap: 8px; min-height: max(38px, var(--cible)); margin: 8px 0 4px; padding: 0 10px; border: 0; border-radius: var(--r-s); background: var(--rail-survol); color: var(--rail-doux); font: inherit; font-size: 14px; text-align: left; cursor: pointer; }
  .rail-cherche kbd { font-family: var(--f-mono); font-size: var(--t-min); background: transparent; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--dock-texte) 30%, transparent); }
  .rail-list { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 2px; overflow-y: auto; scrollbar-width: none; padding-bottom: var(--espace-2); }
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

  .arbre { --rail-l: 288px; }
  .espaces .rail-logo, .espaces .rail-nom, .espaces .rail-cherche { display: none; }
  .espaces .rail-tete { justify-content: flex-end; }
  .rail-grille { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 4px; flex: none; }
  .rail-tuile { position: relative; display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 0; min-height: 56px; padding: 8px 2px 6px; box-sizing: border-box; border-radius: var(--r-s); background: color-mix(in srgb, var(--dock-texte) 5%, transparent); color: var(--rail-doux); font-size: var(--t-min); text-decoration: none; transition: background var(--d) var(--sortie), color var(--d) var(--sortie); }
  .rail-tuile > span { max-width: 100%; }
  .rail-tuile:hover { background: var(--rail-survol); color: var(--dock-texte); }
  .rail-tuile:focus-visible { outline: 2px solid var(--rose-fonce); outline-offset: -2px; }
  .rail-tuile.active { background: var(--rose); color: var(--encre); font-weight: 600; }
  .app-pastille { --logo-corps: #3a3550; display: grid; place-items: center; flex: none; width: 30px; height: 30px; border-radius: 9px; background: #fde8ef; color: #3a3550; }
  .rail-tuile.active .app-pastille, .rail-app.active .rail-ico, .lanceur-app.active .lanceur-ico { background: #fff; }
  .rail-app .rail-ico { --logo-corps: #3a3550; width: 24px; height: 24px; margin-left: -1px; border-radius: 7px; background: #fde8ef; color: #3a3550; }
  .rail-app .rail-ico :global(svg) { width: 20px; height: 20px; }
  .rail-tuile .rail-point { position: absolute; top: 6px; right: 6px; }
  .rail-chevron { display: grid; place-items: center; flex: none; opacity: 0.6; transition: transform var(--d) var(--sortie); }
  .rail-chevron.ouvert { transform: rotate(90deg); }
  .rail-deplie { flex: none; margin: 2px 0 6px 18px; padding-left: 8px; box-shadow: inset 1.5px 0 0 color-mix(in srgb, var(--dock-texte) 14%, transparent); }
  .lanceur { position: fixed; inset: auto; margin: 0; width: min(392px, calc(100vw - 16px)); max-height: calc(100dvh - 16px); overflow-y: auto; padding: 16px; box-sizing: border-box; border: 0; border-radius: var(--r-l); background: var(--surface); color: var(--encre); box-shadow: var(--o3); }
  .lanceur-titre { margin: 0 0 12px; font-family: var(--f-titre); font-size: 17px; font-weight: 700; letter-spacing: -0.02em; }
  .lanceur-grille { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 6px; margin: 0; padding: 0; list-style: none; }
  .lanceur-app { position: relative; min-width: 0; border-radius: var(--r-l); }
  .lanceur-app > a { display: flex; flex-direction: column; align-items: center; gap: 6px; min-width: 0; padding: 14px 6px 12px; border-radius: inherit; color: var(--encre); text-decoration: none; text-align: center; }
  .lanceur-app > a > * { max-width: 100%; }
  .lanceur-app > a:hover { background: var(--papier-2); }
  .lanceur-app > a:focus-visible { outline: 2px solid var(--rose-fonce); outline-offset: -2px; }
  .lanceur-app.active > a { background: var(--rose-doux); }
  .lanceur-ico { --logo-corps: #3a3550; position: relative; display: grid; place-items: center; width: 44px; height: 44px; border-radius: var(--r-s); background: #fde8ef; color: #3a3550; }
  .lanceur-ico :global(svg) { width: 30px; height: 30px; }
  .lanceur-ico .rail-point { position: absolute; top: -2px; right: -2px; }
  .lanceur-app strong { font-size: 14px; }
  .lanceur-sous { margin-top: -4px; font-size: var(--t-min); color: var(--gris); }
  .lanceur-epingle { position: absolute; top: 4px; right: 4px; display: grid; place-items: center; width: 28px; height: 28px; padding: 0; border: 0; border-radius: var(--r-xs); background: transparent; color: var(--gris); opacity: 0; cursor: pointer; }
  .lanceur-app:hover .lanceur-epingle, .lanceur-epingle:focus-visible, .lanceur-epingle.on { opacity: 1; }
  .lanceur-epingle.on { color: var(--rose-texte); }
  .lanceur-epingle:hover { background: var(--papier-3); color: var(--encre); }
  .lanceur-epingle:focus-visible { outline: 2px solid var(--rose-fonce); outline-offset: -2px; }
  @media (pointer: coarse) { .lanceur-epingle { opacity: 1; } }

  .replie { --rail-l: 68px; align-items: center; padding-left: 0; padding-right: 0; }
  .replie .rail-l { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  .replie .rail-tete { flex-direction: column; gap: 6px; padding: 0; }
  .replie .rail-cherche { justify-content: center; width: 44px; padding: 0; }
  .replie .rail-list { align-items: center; width: 100%; }
  .replie .rail-titre { width: 24px; height: 1px; margin: 8px 0; overflow: hidden; background: color-mix(in srgb, var(--dock-texte) 22%, transparent); color: transparent; }
  .replie .rail-item { justify-content: center; width: 44px; padding: 0; }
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
  @media (max-width: 900px) { .rail-bascule { display: none; } }
</style>
