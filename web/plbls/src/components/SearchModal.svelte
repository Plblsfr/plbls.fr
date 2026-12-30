<script lang="ts">
  import { Attente, Bouton, ChampDate, EtatVide, Icon, Modal, Puce, type IconName } from '@plbls/ui-svelte'
  import { onDestroy, onMount, untrack } from 'svelte'
  import Avatar from '../../../apps/estompe/components/Avatar.svelte'
  import CreateJoinModal from '../../../apps/estompe/components/CreateJoinModal.svelte'
  import NewDMModal from '../../../apps/estompe/components/NewDMModal.svelte'
  import { app } from '../../../apps/estompe/lib/store.svelte'
  import { api, ApiError } from '../../../apps/estompe/lib/api'
  import { logout } from '../../../socle/lib/auth'
  import { chercheur, correspond, sources, type Groupe } from '../lib/contenus'
  import { CONTENUS_MAX } from '../../../socle/registre'
  import { lieux } from '../lib/lieux'
  import { apercuMessage } from '../../../apps/estompe/lib/markdown'
  import { fermableParRetour } from '../../../socle/lib/retour'
  import { hrefs, router } from '../../../socle/lib/route.svelte'
  import { garderRecherche, rechercheGardee, searchNav, type Filtre, type IdChoix } from '../../../apps/estompe/lib/search.svelte'
  import { classer, clearRecentSearches, excerpt, fold, highlightTerms, parForce, quote, recentSearches, rememberSearch, suggestions, trier, type Scope } from '../../../apps/estompe/lib/search'
  import { dayOf, isBot, NOM_BOT, timeOf } from '../../../socle/lib/format'
  import { messageOf, notify } from '../../../socle/lib/ui'
  import { platform } from '../../../socle/lib/platform'
  import { openSettings, SANS_MESSAGERIE, searchSettings } from '../../../socle/lib/settings.svelte'
  import { openProfile } from '../../../apps/estompe/lib/profile.svelte'
  import { openReport } from '../signalements/report.svelte'
  import { voice } from '../../../apps/estompe/blocks/vocal/voice.svelte'
  import { isVoiceKind, type ChannelKind, type Message, type Person, type Status } from '../../../apps/estompe/lib/types'

  let { onclose }: { onclose: () => void } = $props()

  const DELAI = 250
  const { convKey, serverId } = untrack(() => ({ convKey: searchNav.convKey, serverId: searchNav.serverId }))
  const inDM = convKey.startsWith('d:')
  const channelName = convKey.startsWith('c:') ? app.channel(convKey.slice(2))?.channel.name : undefined
  const dmName = inDM ? app.nomDm(convKey.slice(2)) : undefined
  const serverName = serverId ? app.servers.find((s) => s.id === serverId)?.name : undefined
  const convNom = inDM ? dmName ?? '' : `# ${channelName ?? ''}`

  const scopes: [Scope, string, string][] = [
    ['all', 'Partout', 'Partout'],
    ...(serverName ? [['server', `Ce serveur (${serverName})`, serverName] as [Scope, string, string]] : []),
    ...(convKey ? [['conv', inDM ? `Cette conversation (${convNom})` : `Ce salon (${convNom})`, convNom] as [Scope, string, string]] : []),
  ]

  const CHOIX: { id: IdChoix; label: string; question: string }[] = [
    { id: 'de', label: 'De quelqu’un', question: 'De qui ?' },
    { id: 'dans', label: 'Dans un salon', question: 'Dans quel salon ?' },
    { id: 'date', label: 'À une date', question: 'Quand ?' },
    { id: 'a', label: 'Avec un fichier', question: 'Avec quoi ?' },
  ]

  const gardee = untrack(() => rechercheGardee(app.meId))
  let query = $state(gardee?.query ?? '')
  let filtresChoisis = $state<Partial<Record<IdChoix, Filtre>>>(gardee?.filtres ?? {})
  let choix = $state<IdChoix | ''>('')
  let garde = ''
  let jour = $state('')
  let scope = $state<Scope>(gardee?.scope ?? 'all')
  let sort = $state<'relevance' | 'date'>(gardee?.sort ?? 'relevance')
  let results = $state<Message[]>(gardee?.results ?? [])
  let more = $state(gardee?.more ?? false)
  let busy = $state(false)
  let erreur = $state('')
  let searched = $state(gardee?.searched ?? '')
  let ailleurs = $state(gardee?.ailleurs ?? false)
  let recents = $state(recentSearches())
  let actif = $state('')
  let sentinel = $state<HTMLElement>()
  let sous = $state<'' | 'create' | 'dm'>('')
  let contenus = $state.raw<Groupe[]>([])
  let attendus = $state(0)
  let seq = 0
  let reprise = !!gardee?.searched
  onMount(() => { if (gardee) document.querySelector<HTMLInputElement>('#search-input')?.select() })
  onDestroy(() => garderRecherche({ moi: app.meId, convKey, serverId, query: choix ? garde : query, filtres: $state.snapshot(filtresChoisis), searched, scope, sort, results: $state.snapshot(results) as Message[], more, ailleurs }))

  const brut = $derived(choix ? '' : [query.trim(), ...Object.values(filtresChoisis).map((f) => f.insert)].filter(Boolean).join(' '))
  const scopeParams = $derived(
    scope === 'server' ? { server_id: serverId } : scope === 'conv' ? (inDM ? { dm_id: convKey.slice(2) } : { channel_id: convKey.slice(2) }) : {},
  )
  const hints = $derived(choix ? [] : suggestions(query, {
    pseudos: [...new Set(scope === 'all' ? app.servers.flatMap((s) => app.details[s.id]?.members.map((m) => m.pseudo) ?? []).concat(app.dms.map((d) => d.other.pseudo)) : app.pseudosOf(convKey))],
    channels: [...new Set((scope === 'all' ? app.servers : app.servers.filter((s) => s.id === serverId)).flatMap((s) => app.details[s.id]?.channels.filter((c) => c.kind === 'text').map((c) => c.name) ?? []))],
    servers: app.servers.map((s) => s.name),
  }))
  const terms = $derived(highlightTerms(searched))

  interface Entree { id: string; icone?: IconName; personne?: Person; label: string; detail?: string; kbd?: string; mots?: string; run: () => void }
  interface Section { id: string; titre: string; items: Entree[] }

  const KIND_ICON: Record<ChannelKind, IconName> = { text: 'hash', voice: 'vol', cinema: 'film', videos: 'video', music: 'casque' }
  const STATUTS: [Status, string][] = [['online', 'En ligne'], ['idle', 'Absent'], ['dnd', 'Ne pas déranger']]
  const pages = (platform.slots.settingsPages ?? []).filter((p) => p.visible())
  const services = lieux()
  const recherche = chercheur(sources())

  function go(href: string) {
    onclose()
    router.go(href)
  }
  function puis(f: () => unknown) {
    onclose()
    void f()
  }
  const champ = () => document.getElementById('search-input')?.focus()

  const saisie = $derived(query.trimStart())
  const prefixe = $derived(!choix && ['>', '@', '#'].includes(saisie[0]) ? saisie[0] : '')
  const texte = $derived(fold((prefixe ? saisie.slice(1) : saisie).trim()))
  const libre = $derived(!choix && !/\S:\S|\S:$/.test(query) && !Object.keys(filtresChoisis).length)
  const profond = $derived(libre && !prefixe && texte.length >= 3)

  const personnes = $derived.by(() => {
    const out = new Map<string, Person & { surnoms: string[]; dm?: string }>()
    for (const d of app.dms) out.set(d.other.id, { id: d.other.id, pseudo: d.other.pseudo, surnoms: [], dm: d.id })
    for (const s of app.servers) {
      for (const m of app.details[s.id]?.members ?? []) {
        const p = out.get(m.id) ?? { id: m.id, pseudo: m.pseudo, surnoms: [] }
        if (m.nickname) p.surnoms.push(m.nickname)
        if (!isBot(m.id)) out.set(m.id, p)
      }
    }
    out.delete(app.meId)
    return [...out.values()]
  })

  async function ecrire(p: (typeof personnes)[number]) {
    if (p.dm) return go(hrefs.dm(p.dm))
    onclose()
    try {
      const dm = await api.openDM(p.pseudo)
      app.addDm(dm)
      router.go(hrefs.dm(dm.id))
    } catch (e) { notify.error(e, `La conversation avec ${p.pseudo} ne s’ouvre pas`) }
  }

  const gens = $derived.by<Entree[]>(() => {
    if (!libre || prefixe === '>' || prefixe === '#' || (!texte && prefixe !== '@')) return []
    const trouves = texte ? classer(personnes, texte, (p) => [[isBot(p.id) ? NOM_BOT : p.pseudo, ...p.surnoms].join(' ')]) : personnes
    return trouves.slice(0, texte ? 5 : 50).map((p) => {
      const label = p.surnoms.find((s) => texte && fold(s).includes(texte) && !fold(p.pseudo).includes(texte)) ?? app.nomDe(p.id, p.pseudo)
      return { id: `p:${p.id}`, personne: p, label, detail: label === p.pseudo || isBot(p.id) ? 'Message privé' : p.pseudo, run: () => void ecrire(p) }
    })
  })

  const destinations = $derived.by<Entree[]>(() => {
    const out: Entree[] = []
    if (prefixe !== '#') {
      out.push({ id: 'accueil', icone: 'maison', label: 'Accueil', mots: 'messagerie messages discussions', run: () => go(hrefs.home()) })
      for (const l of services) out.push({ id: `l:${l.href}`, icone: l.icone, label: l.label, detail: l.detail, mots: l.mots, run: () => go(l.href) })
      for (const s of app.servers) out.push({ id: `s:${s.id}`, icone: 'calque', label: s.name, detail: 'Serveur', run: () => go(hrefs.channel(s.id)) })
    }
    for (const s of app.servers) {
      for (const c of app.details[s.id]?.channels ?? []) out.push({ id: `c:${c.id}`, icone: KIND_ICON[c.kind] ?? 'hash', label: c.name, detail: s.name, run: () => go(hrefs.channel(s.id, c.id)) })
    }
    return out
  })

  const salonVocal = $derived.by(() => {
    const r = router.current
    if (r.name !== 'channel' || !r.channelId) return null
    const c = app.channel(r.channelId)
    if (!c || !isVoiceKind(c.channel.kind) || !app.can(c.server.id, 'connect', c.channel.id)) return null
    if (voice.channelId === c.channel.id && voice.state !== 'idle') return null
    return { id: c.channel.id, name: c.channel.name, serveur: c.server.id }
  })

  const discussions = $derived(app.phase !== 'sections')
  const actions = $derived.by<Entree[]>(() => [
    ...(discussions ? [
    { id: 'dm', icone: 'bulle', label: 'Nouveau message privé', mots: 'écrire', run: () => (sous = 'dm') },
    { id: 'serveur', icone: 'plus', label: 'Créer ou rejoindre un serveur', mots: 'invitation', run: () => (sous = 'create') },
    ...(salonVocal ? [{ id: 'vocal', icone: 'vol', label: `Rejoindre « ${salonVocal.name} »`, run: () => puis(() => voice.join(salonVocal.id, { muet: !app.can(salonVocal.serveur, 'speak', salonVocal.id) })) } satisfies Entree] : []),
    ...(voice.state !== 'idle' ? [
      { id: 'micro', icone: voice.muted ? 'mic' : 'micoff', label: voice.muted ? 'Réactiver le micro' : 'Couper le micro', kbd: 'Alt Maj M', run: () => puis(() => voice.toggleMute()) },
      { id: 'casque', icone: voice.deafened ? 'casque' : 'casqueoff', label: voice.deafened ? 'Remettre le son' : 'Couper le son', mots: 'sourdine casque', kbd: 'Alt Maj D', run: () => puis(() => voice.toggleDeafen()) },
      { id: 'quitter', icone: 'raccroche', label: 'Quitter le vocal', mots: 'raccrocher', run: () => puis(() => voice.leave()) },
    ] satisfies Entree[] : []),
    { id: 'bug', icone: 'bug', label: 'Signaler un bug', mots: 'problème aide', kbd: platform.reportShortcut ? 'Ctrl Alt B' : undefined, run: () => puis(() => openReport()) },
    ...STATUTS.map(([st, label]): Entree => ({
      id: `statut:${st}`, icone: 'perso', label: `Statut : ${label}`, detail: (app.statuses[app.meId] ?? 'online') === st ? 'actuel' : undefined,
      run: () => puis(() => app.setStatus(st).catch((err) => notify.error(err, 'Changement de statut impossible'))),
    })),
    { id: 'profil', icone: 'perso', label: 'Voir mon profil', run: () => puis(() => openProfile(app.meId, serverId)) },
    ] satisfies Entree[] : []),
    { id: 'parametres', icone: 'reglages', label: 'Paramètres', mots: 'réglages', run: () => puis(() => openSettings('account')) },
    { id: 'sortie', icone: 'sortie', label: 'Se déconnecter', mots: 'déconnexion', run: () => puis(() => logout()) },
  ])

  const reglages = $derived.by<Entree[]>(() => {
    if (!libre || !texte || prefixe === '@' || prefixe === '#') return []
    const trouves = searchSettings(texte, pages, platform.slots.settingsIndex).filter((t) => discussions || SANS_MESSAGERIE.includes(t.id))
      .flatMap((t) => [...(fold(t.label).includes(texte) ? [{ onglet: t.id, label: t.label, detail: 'Paramètres' }] : []), ...t.hits.filter((h) => h !== t.label && h !== 'Se déconnecter').map((h) => ({ onglet: t.id, label: h, detail: `Paramètres › ${t.label}` }))])
    return trier(trouves, texte, (r) => [r.label]).slice(0, 5).map((r) => ({ id: `r:${r.onglet}:${r.label}`, icone: 'reglages', label: r.label, detail: r.detail, run: () => puis(() => openSettings(r.onglet)) }))
  })

  const lire = (e: Entree): [string, string?] => [e.label, `${e.detail ?? ''} ${e.mots ?? ''}`]
  const aller = $derived(!libre || prefixe === '>' || prefixe === '@' ? [] : texte ? classer(destinations, texte, lire).slice(0, 5) : prefixe === '#' ? destinations.slice(0, 50) : [])
  const faire = $derived(!libre || prefixe === '@' || prefixe === '#' ? [] : texte ? classer(actions, texte, lire).slice(0, 5) : prefixe === '>' ? actions : actions.slice(0, 4))

  const recul = (jours: number) => {
    const d = new Date()
    d.setDate(d.getDate() - jours)
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
  }
  const option = (id: IdChoix, label: string, insert: string, reste: Partial<Entree> = {}): Entree => ({ id: `o:${insert}`, label, run: () => retenir(id, { label, insert }), ...reste })
  const options = $derived.by<Entree[]>(() => {
    if (choix === 'de') return [
      option('de', 'Moi', `de:${quote(app.pseudo)}`, { personne: { id: app.meId, pseudo: app.pseudo } }),
      ...personnes.map((p) => option('de', isBot(p.id) ? NOM_BOT : p.pseudo, `de:${quote(p.pseudo)}`, { personne: p, mots: p.surnoms.join(' ') })),
    ]
    if (choix === 'dans') return app.servers.flatMap((s) => (app.details[s.id]?.channels ?? []).filter((c) => c.kind === 'text').map((c) => option('dans', `# ${c.name}`, `dans:${quote(`#${c.name}`)} serveur:${quote(s.name)}`, { icone: 'hash', label: c.name, detail: s.name })))
    if (choix === 'date') return [
      option('date', 'Aujourd’hui', `pendant:${recul(0)}`, { icone: 'horloge' }), option('date', 'Hier', `pendant:${recul(1)}`, { icone: 'horloge' }),
      option('date', 'Ces 7 derniers jours', `après:${recul(7)}`, { icone: 'horloge' }), option('date', 'Ces 30 derniers jours', `après:${recul(30)}`, { icone: 'horloge' }),
    ]
    if (choix === 'a') return [option('a', 'Un fichier', 'a:fichier', { icone: 'file' }), option('a', 'Une photo', 'a:image', { icone: 'image' }), option('a', 'Une vidéo', 'a:vidéo', { icone: 'video' }), option('a', 'Un lien', 'a:lien', { icone: 'lien' }), option('a', 'Un sondage', 'a:sondage', { icone: 'sondage' })]
    return []
  })

  function choisir(id: IdChoix) {
    garde = query
    query = ''
    jour = ''
    actif = ''
    choix = id
    champ()
  }
  function finir() {
    choix = ''
    query = garde
    garde = ''
    actif = ''
    champ()
  }
  function retenir(id: IdChoix, f: Filtre) {
    filtresChoisis = { ...filtresChoisis, [id]: { label: id === 'de' && f.label !== 'Moi' ? `De ${f.label}` : id === 'de' ? 'De moi' : f.label, insert: f.insert } }
    finir()
  }
  function oublier(id: IdChoix) {
    const reste = { ...filtresChoisis }
    delete reste[id]
    filtresChoisis = reste
    champ()
  }
  $effect(() => (choix ? fermableParRetour(finir) : undefined))

  const question = $derived(CHOIX.find((c) => c.id === choix)?.question ?? '')
  const visibles = $derived(contenus.map((g) => ({ ...g, items: g.q === texte ? g.items : g.items.filter((c) => correspond(c, texte)) })))
  const trouvees = $derived<Section[]>((choix
    ? [{ id: 'option', titre: question, items: (texte ? classer(options, texte, lire) : options).slice(0, 50) }]
    : [
        { id: 'filtre', titre: 'Préciser', items: hints.map((s): Entree => ({ id: `f:${s.insert}`, icone: 'filtre', label: s.label, run: () => { query = s.insert; actif = ''; champ() } })) },
        { id: 'personne', titre: 'Personnes', items: gens },
        { id: 'aller', titre: 'Aller à', items: aller },
        { id: 'reglage', titre: 'Réglages', items: reglages },
        { id: 'action', titre: 'Actions', items: faire },
        ...visibles.map((g) => ({ id: `g-${g.id}`, titre: g.titre, items: g.items.map((c): Entree => ({ id: `${g.id}:${c.id}`, icone: g.icone, label: c.titre, detail: c.detail, run: () => puis(c.ouvrir) })) })),
      ]
  ).filter((s) => s.items.length))
  const sections = $derived(choix || !texte ? trouvees : parForce(trouvees, texte, (s) => s.items.map((e) => e.label)))

  function where(m: Message): { group: string; href: string } {
    if (m.dm_id) return { group: `Message privé avec ${app.nomDm(m.dm_id) ?? 'quelqu’un'}`, href: hrefs.dm(m.dm_id) }
    const c = app.channel(m.channel_id!)
    return { group: c ? `${c.server.name} › # ${c.channel.name}` : 'Salon', href: c ? hrefs.channel(c.server.id, c.channel.id) : '' }
  }
  const auteur = (m: Message) => app.nomDe(m.author.id, m.author.pseudo, m.channel_id ? app.channel(m.channel_id)?.server.id : undefined)
  const pluriel = (n: number, mot: string) => `${n} ${mot}${n > 1 ? 's' : ''}`

  const groups = $derived.by(() => {
    const out: { group: string; ici: boolean; items: { m: Message; href: string }[] }[] = []
    for (const m of results) {
      const w = where(m)
      let g = out.find((x) => x.group === w.group)
      if (!g) out.push((g = { group: w.group, ici: (m.dm_id ? `d:${m.dm_id}` : `c:${m.channel_id}`) === convKey, items: [] }))
      g.items.push({ m, href: w.href })
    }
    return out.sort((a, b) => Number(b.ici) - Number(a.ici))
  })

  const frais = $derived(!!brut && searched === brut)
  const messages = $derived(frais ? groups.flatMap((g) => g.items.map(({ m, href }): Entree => ({ id: `m:${m.id}`, label: m.id, run: () => open(m, href) }))) : [])
  const entrees = $derived([...sections.flatMap((s) => s.items), ...messages])
  const rangDe = $derived(new Map(entrees.map((e, i) => [e.id, i])))
  const choisi = $derived(entrees.find((e) => e.id === actif) ?? (texte || brut || choix ? entrees.find((e) => !e.id.startsWith('f:')) : undefined))
  const index = $derived(choisi ? rangDe.get(choisi.id)! : -1)
  const vide = $derived(frais && !busy && !erreur && !entrees.length && !attendus)

  async function run(older = false, demande = false) {
    const q = brut
    if (!q || busy && older) return
    if (!discussions) { searched = q; return }
    const mine = ++seq
    busy = true
    erreur = ''
    try {
      let page = await api.search(q, older && ailleurs ? {} : scopeParams, sort, older ? results.length : 0)
      if (mine !== seq) return
      if (!older) {
        const rien = !page.messages.length && scope !== 'all'
        if (rien) page = await api.search(q, {}, sort, 0)
        if (mine !== seq) return
        ailleurs = rien && page.messages.length > 0
      }
      results = older ? [...results, ...page.messages] : page.messages
      more = page.has_more
      searched = q
    } catch (e) {
      if (mine !== seq) return
      if (!older) { results = []; more = false; searched = q }
      if (older || demande || !(e instanceof ApiError && e.status === 400)) erreur = messageOf(e, 'Les messages ne répondent pas.')
    } finally {
      if (mine === seq) busy = false
    }
  }

  $effect(() => {
    const q = brut
    void scope
    void sort
    if (reprise) { reprise = false; return }
    if (q && (texte.length >= 3 || !libre)) {
      const t = setTimeout(() => void run(), DELAI)
      return () => clearTimeout(t)
    }
    untrack(() => {
      seq++
      busy = false
      results = []
      more = false
      searched = ''
      erreur = ''
      ailleurs = false
    })
  })

  $effect(() => {
    if (!profond) { recherche.annuler(); contenus = []; attendus = 0; return }
    const q = texte
    const t = setTimeout(() => {
      attendus = untrack(() => recherche.chercher(q, (g) => {
        attendus--
        contenus = recherche.ranger([...contenus.filter((x) => x.id !== g.id), g])
      }))
    }, DELAI)
    return () => { clearTimeout(t); recherche.annuler() }
  })

  $effect(() => {
    if (!sentinel || !more) return
    const o = new IntersectionObserver((e) => { if (e[0].isIntersecting && !busy) void run(true) }, { rootMargin: '200px' })
    o.observe(sentinel)
    return () => o.disconnect()
  })

  $effect(() => {
    if (actif && index >= 0) document.getElementById(`palette-${index}`)?.scrollIntoView({ block: 'nearest' })
  })

  function retenirRecherche() {
    if (query.trim() && !choix) recents = rememberSearch(query.trim())
  }

  function valider() {
    if (choisi) return choisi.run()
    if (!brut) return
    retenirRecherche()
    void run(false, true)
  }

  function onkeydown(e: KeyboardEvent) {
    const n = entrees.length
    if (n && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
      e.preventDefault()
      actif = entrees[e.key === 'ArrowDown' ? (index + 1) % n : index <= 0 ? n - 1 : index - 1].id
    } else if (e.key === 'Tab' && !e.shiftKey && hints.length) {
      e.preventDefault()
      ;(entrees.find((x) => x.id === actif) ?? entrees[0]).run()
    } else if (choix && (e.key === 'Escape' || (e.key === 'Backspace' && !query))) {
      e.preventDefault()
      e.stopPropagation()
      finir()
    } else if (e.key === 'Enter') {
      e.preventDefault()
      valider()
    }
  }

  function open(m: Message, href: string) {
    if (!href) return
    retenirRecherche()
    onclose()
    router.go(`${href}/${m.id}`)
  }
</script>

{#if sous === 'create'}
  <CreateJoinModal {onclose} />
{:else if sous === 'dm'}
  <NewDMModal {onclose} />
{:else}
  <Modal title="Rechercher" wide {onclose}>
    <div class="palette">
      <form class="barre" onsubmit={(e) => { e.preventDefault(); valider() }}>
        <span class="barre-icone" aria-hidden="true"><Icon name="cherche" size={20} /></span>
        <!-- svelte-ignore a11y_autofocus -->
        <input id="search-input" class="champ" type="search" placeholder={question || 'Un nom, un salon, un mot…'} bind:value={query} {onkeydown} oninput={() => (actif = '')} maxlength="200" autofocus autocomplete="off" enterkeyhint="search" aria-label="Rechercher" aria-controls="palette-liste palette-messages" aria-activedescendant={index >= 0 ? `palette-${index}` : undefined} {@attach (n) => { const t = setTimeout(() => n.focus()); return () => clearTimeout(t) }} />
        {#if query || choix}<button type="button" class="v-ib sm effacer" aria-label={choix ? 'Revenir à la recherche' : 'Effacer la saisie'} onclick={() => { if (choix) return finir(); query = ''; actif = ''; champ() }}><Icon name="x" size={16} /></button>{/if}
      </form>
      <div class="corps">
        {#if choix === 'date'}
          <div class="jour"><ChampDate label="Un jour précis" bind:value={jour} max={recul(0)} onchange={() => { if (jour) retenir('date', { label: `Le ${dayOf(`${jour}T12:00`)}`, insert: `pendant:${jour}` }) }} /></div>
        {/if}
        <div id="palette-liste" role="listbox" aria-label="Propositions">
          {#each sections as s (s.id)}
            <div role="group" aria-labelledby="palette-g-{s.id}">
              <div class="v-mh" id="palette-g-{s.id}">{s.titre}</div>
              {#each s.items as e (e.id)}
                {@const i = rangDe.get(e.id)!}
                <div class="v-mi entree" class:on={i === index} id="palette-{i}" role="option" tabindex="-1" aria-selected={i === index} onclick={() => e.run()} onkeydown={(ev) => { if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); e.run() } }} onpointermove={() => (actif = e.id)}>
                  {#if e.personne}<Avatar pseudo={e.personne.pseudo} userId={e.personne.id} size="sm" />{:else if e.icone}<span class="entree-icone"><Icon name={e.icone} size={18} /></span>{/if}
                  <span class="v-ell entree-label">{e.label}</span>
                  {#if e.detail}<span class="v-mute entree-detail v-ell">{e.detail}</span>{/if}
                  {#if e.kbd}<span class="v-kbd">{e.kbd}</span>{:else if i === index}<span class="v-kbd">Entrée</span>{/if}
                </div>
              {/each}
            </div>
          {/each}
        </div>
        {#if choix && !sections.length}<EtatVide discret>Rien ne correspond à « {query.trim()} ».</EtatVide>{/if}

        {#if !choix && !brut && recents.length}
          <section>
            <div class="recents-tete"><span class="v-mh grow">Dernières recherches</span><Bouton variante="discret" compact onclick={() => { clearRecentSearches(); recents = [] }}>Effacer</Bouton></div>
            {#each recents.slice(0, 5) as r (r)}<button class="v-mi recent" onclick={() => { query = r; champ() }}><Icon name="horloge" size={18} /><span class="v-ell">{r}</span></button>{/each}
          </section>
        {/if}

        {#if !choix && !prefixe}
          <section class="resultats" aria-label="Résultats">
            {#if discussions}
              <div class="v-mh" role="status">Messages{frais && results.length ? ` · ${more ? `plus de ${results.length} résultats` : pluriel(results.length, 'résultat')}` : ''}</div>
              <div class="affiner">
                {#each CHOIX as c (c.id)}
                  {@const f = filtresChoisis[c.id]}
                  {#if f}<Puce actif onretirer={() => oublier(c.id)} labelRetirer="Retirer « {f.label} »">{f.label}</Puce>{:else}<Puce contour onclick={() => choisir(c.id)}>{c.label}</Puce>{/if}
                {/each}
                {#if scopes.length > 1}
                  <div class="v-seg" role="group" aria-label="Où">
                    {#each scopes as [v, label, court] (v)}<button type="button" aria-pressed={scope === v} aria-label={label} title={label} onclick={() => (scope = v)}><span class="v-ell">{court}</span></button>{/each}
                  </div>
                {/if}
                {#if results.length}
                  <div class="v-seg" role="group" aria-label="Tri">
                    <button type="button" aria-pressed={sort === 'relevance'} onclick={() => (sort = 'relevance')}>Pertinence</button>
                    <button type="button" aria-pressed={sort === 'date'} onclick={() => (sort = 'date')}>Plus récents</button>
                  </div>
                {/if}
              </div>
            {/if}
            {#if ailleurs}<p class="v-note ailleurs" role="status">Rien dans {scope === 'conv' ? convNom : serverName}. Ailleurs :</p>{/if}
            {#if !results.length && (busy || erreur)}
              <Attente texte="Recherche dans les messages…" {erreur} reessayer={() => run(false, true)} />
            {:else if vide}
              <EtatVide icone="cherche" titre={query.trim() ? `Aucun résultat pour « ${query.trim()} ».` : 'Aucun message ne correspond.'} />
            {:else if discussions && frais && !busy && !results.length}
              <EtatVide discret>Aucun message ne correspond.</EtatVide>
            {/if}
            <div id="palette-messages" role="listbox" aria-label="Messages trouvés">
              {#each groups as g (g.group)}
                <div role="group" aria-label={g.group}>
                  <div class="groupe">{g.group}</div>
                  {#each g.items as { m, href } (m.id)}
                    {@const i = rangDe.get(`m:${m.id}`) ?? -1}
                    <div class="hit" class:on={i >= 0 && i === index} id={i >= 0 ? `palette-${i}` : undefined} role="option" tabindex="-1" aria-selected={i >= 0 && i === index} onclick={() => open(m, href)} onkeydown={(ev) => { if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); open(m, href) } }} onpointermove={() => (actif = `m:${m.id}`)}>
                      <Avatar pseudo={m.author.pseudo} userId={m.author.id} serverId={m.channel_id ? app.channel(m.channel_id)?.server.id : undefined} size="sm" />
                      <span class="hit-corps">
                        <span class="hit-tete"><b class="v-ell">{auteur(m)}</b><span class="v-note hit-date">{dayOf(m.created_at)} {timeOf(m.created_at)}</span></span>
                        <span class="hit-texte">{#each excerpt(apercuMessage(m.content), terms) as p}{#if p.hit}<mark>{p.text}</mark>{:else}{p.text}{/if}{/each}</span>
                        {#if m.attachments.length}<span class="v-note hit-pj"><Icon name="trombone" size={14} /> {pluriel(m.attachments.length, 'fichier')}</span>{/if}
                      </span>
                    </div>
                  {/each}
                </div>
              {/each}
            </div>
            {#if more}<div bind:this={sentinel} class="suite">{#if busy || erreur}<Attente texte="Suite des résultats…" {erreur} reessayer={() => run(true)} />{/if}</div>{/if}
          </section>
        {/if}
      </div>
      <div class="pied v-note" aria-hidden="true">
        <span><span class="v-kbd">↑</span> <span class="v-kbd">↓</span> parcourir</span>
        <span><span class="v-kbd">Entrée</span> ouvrir</span>
        <span><span class="v-kbd">Échap</span> fermer</span>
      </div>
    </div>
  </Modal>
{/if}

<style>
  :global(plbls-modal:has(.palette) .plbls-modal__entete) { padding: 14px 16px 0 20px; align-items: center; }
  :global(plbls-modal:has(.palette) .plbls-modal__entete > h3) { font-size: 15px; color: var(--gris); }
  :global(plbls-modal:has(.palette) .plbls-modal__fond) { inset: var(--vvt, 0px) 0 auto; height: var(--vvh, 100dvh); }
  :global(plbls-modal:has(.palette) .plbls-modal__corps) { height: min(560px, 76dvh, var(--vvh, 100dvh) - 116px); padding: 0; overflow: hidden; }
  :global(plbls-modal:has(.palette) .plbls-modal) { overflow: hidden; }
  .palette { height: 100%; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr) auto; }
  .barre { display: flex; align-items: center; gap: 10px; padding: 10px 16px 12px; border-bottom: 1px solid var(--trait); }
  .barre-icone { display: inline-flex; color: var(--gris); }
  .champ { flex: 1; min-width: 0; height: 40px; padding: 0 4px; border: 0; border-radius: var(--r-xs); background: transparent; color: var(--encre); font: inherit; font-size: 17px; }
  .champ::placeholder { color: var(--gris-2); text-overflow: ellipsis; }
  .champ::-webkit-search-cancel-button, .champ::-webkit-search-decoration { -webkit-appearance: none; appearance: none; }
  .effacer { flex: none; color: var(--gris); }
  .champ:focus-visible { outline: none; box-shadow: var(--halo); }
  .corps { min-height: 0; overflow: auto; padding: 8px; display: flex; flex-direction: column; gap: 8px; }
  .jour { padding: 4px 10px; }
  .entree { height: auto; min-height: 40px; padding-block: 6px; }
  .entree:not(.on):hover { background: var(--papier-2); }
  .entree-icone { flex: none; display: grid; place-items: center; width: 24px; }
  .entree-label { min-width: 0; }
  .entree-detail { flex: 1 1 0; min-width: 48px; text-align: right; margin-left: auto; font-size: 12px; }
  .entree-detail ~ .v-kbd { margin-left: 0; }
  .entree .v-kbd { flex: none; }
  .resultats :global(:is(.v-empty, .etat-vide-discret)) { margin-inline: 10px; }
  .resultats { display: flex; flex-direction: column; gap: 4px; }
  .affiner { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 2px 10px 6px; }
  .affiner .v-seg { max-width: 100%; min-width: 0; }
  .affiner .v-seg > button { min-width: 0; max-width: 200px; }
  .affiner .v-seg > button:focus-visible { outline: none; box-shadow: var(--anneau-in); }
  .ailleurs { margin: 4px 10px; }
  .groupe { margin: 8px 10px 2px; font-size: 12px; font-weight: 600; color: var(--gris); overflow-wrap: anywhere; }
  .hit { display: flex; align-items: flex-start; gap: 10px; width: 100%; padding: 10px; border-radius: var(--r-s); color: var(--encre); font-size: 14px; cursor: pointer; }
  .hit.on { background: var(--rose-doux); }
  .hit-corps { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .hit-tete { display: flex; align-items: baseline; gap: 8px; }
  .hit-date { flex: none; font-size: 12px; }
  .hit-texte { overflow-wrap: anywhere; white-space: pre-wrap; }
  .hit-pj { display: inline-flex; align-items: center; gap: 6px; }
  .hit mark { padding: 0 2px; border-radius: 3px; background: var(--rose); color: var(--encre); }
  .suite { display: grid; place-items: center; padding: 12px; }
  .recents-tete { display: flex; align-items: center; gap: 8px; padding-right: 4px; }
  .recent { width: 100%; min-height: 40px; gap: 14px; color: var(--gris); }
  .pied { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 14px; padding: 10px 16px; border-top: 1px solid var(--trait); background: var(--surface-2); font-size: 12px; }
  @media (max-width: 700px) {
    .pied, .entree .v-kbd { display: none; }
  }
  @media (pointer: coarse) {
    .champ { height: 44px; }
    .effacer { width: 44px; height: 44px; }
    .entree, .recent { min-height: 48px; }
    .affiner :global(.v-chip), .affiner .v-seg > button { height: 44px; }
    .pied, .entree .v-kbd { display: none; }
  }
</style>
