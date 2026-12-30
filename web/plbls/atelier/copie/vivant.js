;(() => {
  const g = self, page = g.document
  if (!page || !g.COPIE) return
  const { DOSSIER, tables, chercher, lien, json, emettre } = g.COPIE
  const API = 'http://localhost:18080', FILMS = 'http://localhost:18092'
  const BANDE = '4650aae6-918e-48c7-a003-5f79f7ce90bf'
  const SALON = '319ef6f1-8cdc-4ee3-80f6-d2a3b5852c05', JEUX = '316862e2-a799-4b2d-88de-c592372deabe', CALME = 'af3e9793-f556-43cc-b740-85571a3b643f', CINE = 'cb6f2db5-9b6d-4444-b9fd-2f0ba0af80e4'
  const [MOI, THEO, INES, MAX, SARAH, YANIS, LEA, NORA, JULES, ELISE, HUGO] = ['9e701ba6-3c6d-4a43-a17a-38d866e3c9b9', 'e2eb7a33-1876-4663-a3ed-dc34d17346d7', 'e976ce1b-a066-49f1-9419-04e218f14974', '8eb55a6b-9c29-43ad-8911-ef2501f82c95', 'd43b62c0-df60-4202-9c37-c83beead69fe', 'fd4f015e-ef81-444c-8d66-52ed024b6b6c', '879dca5e-da30-4386-af5f-3f8b38db2145', '7b493d73-1ab4-4988-a7cd-2f52fbcc4c00', 'dcd221bc-7e40-4097-af1e-9bd093ef673c', 'eac6f8a7-1631-47ec-a7b6-25878c55fabf', 'c287a540-2ef4-4444-8338-ede07e111373']
  const NOMS = { [MOI]: 'Camille', [THEO]: 'theo.m', [INES]: 'ines_b', [MAX]: 'Max', [SARAH]: 'Sarah.L', [YANIS]: 'yaya', [LEA]: 'lea-f', [NORA]: 'Nora', [JULES]: 'jules-d', [ELISE]: 'elise_g', [HUGO]: 'Hugo' }
  const iso = (d = 0) => new Date(Date.now() + d * 1000).toISOString()
  const id = () => Math.random().toString(36).slice(2, 12)
  const dans = (s, f) => setTimeout(f, s * 1000)
  const pause = (ms) => new Promise((r) => setTimeout(r, ms))
  try { sessionStorage.removeItem('estompe.vocal') } catch {}

  const fichiers = {}
  const fichier = (f) => (fichiers[f] ??= g.fetch(DOSSIER + 'media/' + f).then((r) => r.blob()).then((b) => URL.createObjectURL(b)))
  let photos
  const photo = async (n) => { photos ??= tables.then(({ r }) => Object.keys(r).filter((k) => /\/media\/[^/]+\/thumbnail/.test(k) && r[k][3])); const l = await photos; return lien((await tables).r[l[(n * 7) % l.length]][3]) }
  const somme = (s) => [...s].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 9973, 7)
  const enVideo = new Set()

  let titres
  const titreDe = (film) => { titres ??= tables.then(({ r }) => { const t = {}; for (const [k, v] of Object.entries(r)) if (k.startsWith('GET ' + FILMS) && v[2]?.includes('"kind"')) { const o = JSON.parse(v[2]); for (const x of o.items ?? [o]) if (x?.id && x.title) t[x.id] = x } return t }); return titres.then((t) => t[film]) }
  const nomFilm = (t) => (!t ? '' : t.kind === 'episode' ? `${t.series_title} · S${t.season} E${t.episode} · ${t.title}` : t.title)

  const vocal = {
    [SALON]: [{ u: THEO, camera: true }, { u: INES }, { u: MAX, screen: true }],
    [CINE]: [{ u: SARAH }, { u: YANIS, muet: true }],
    [CALME]: [{ u: LEA }, { u: NORA, muet: true }],
    [JEUX]: [{ u: JULES }, { u: ELISE }, { u: HUGO, camera: true }],
  }
  for (const [i, l] of Object.values(vocal).entries()) l.forEach((p, j) => (p.depuis = iso(-60 * (17 + i * 23 - j * 4))))
  const salles = new Map()
  let ici = null
  const gens = (cid) => [...(vocal[cid] ?? []).map((p) => p.u), ...(ici === cid ? [MOI] : [])]
  const participant = (p) => ({ user_id: p.u, pseudo: NOMS[p.u], since: p.depuis, screen: !!p.screen, camera: !!p.camera, mic_off: !!p.mic_off, sound_off: !!p.sound_off })
  let serveurs
  const serveurDe = async (cid) => { serveurs ??= tables.then(({ r }) => { const s = {}; for (const [k, v] of Object.entries(r)) { const m = /\/servers\/([^/]+)$/.exec(k.split('?')[0]); if (m && v[2]?.includes('"channels"')) for (const c of JSON.parse(v[2]).channels ?? []) s[c.id] = m[1] } return s }); return (await serveurs)[cid] ?? BANDE }
  const bouge = async (cid, u, joined) => emettre('voice.state', { channel_id: cid, server_id: await serveurDe(cid), user_id: u, pseudo: NOMS[u], joined, at: iso() })

  const sessions = { watch: {}, music: {}, cinema: {} }
  const MORCEAUX = [['Marée basse', 'Les Heures Pâles', 'Sel', 214], ['Rue des Tilleuls', 'Oriane Vasseur', 'Trottoirs', 187], ['Néons', 'Brume 92', 'Périphérique', 243], ['La maison d’en face', 'Les Heures Pâles', 'Sel', 201], ['Sans retour', 'Kilo Tango', 'Départementale', 226], ['Petite lumière', 'Oriane Vasseur', 'Trottoirs', 172], ['Dimanche soir', 'Brume 92', 'Périphérique', 259], ['Pluie fine', 'Atelier Nord', 'Novembre', 198]]
    .map(([title, artist, album, duration], i) => ({ id: `morceau-000${i}`.slice(0, 11), title, artist, album, duration, cover: `/music/cover/morceau-000${i}` }))
  const article = async (lienVideo, u, kind) => {
    const base = { id: id(), by: NOMS[u], by_id: u }
    if (lienVideo.startsWith('film:')) { const video = lienVideo.slice(5), t = await titreDe(video); return { ...base, provider: 'film', video, meta: { title: nomFilm(t), artist: '', album: '', duration: 600, cover: '' } } }
    const yt = /(?:youtu\.be\/|[?&]v=|\/shorts\/|\/embed\/)([\w-]{11})/.exec(lienVideo)?.[1]
    if (kind === 'music') { const { id: v, ...meta } = MORCEAUX.find((m) => m.id === yt) ?? MORCEAUX[somme(lienVideo) % MORCEAUX.length]; return { ...base, provider: 'youtube', video: yt ?? v, meta } }
    if (yt) return { ...base, provider: 'youtube', video: yt, meta: { title: 'Une nuit au refuge, le film', artist: '', album: '', duration: 600, cover: '' } }
    let nom = 'Vidéo'; try { nom = new URL(lienVideo).hostname.replace('www.', '') } catch {}
    enVideo.add(lienVideo)
    return { ...base, provider: 'file', video: lienVideo, meta: /\.\w{3,4}($|\?)/.test(lienVideo) ? undefined : { title: `Vidéo de ${nom}`, artist: '', album: '', duration: 600, cover: '' } }
  }
  const neuf = (it, hote) => ({ rev: Date.now(), provider: it.provider, video: it.video, meta: it.meta, playing: true, pos: 0, rate: 1, at: iso(), host: hote, host_only: it.provider === 'film', by: it.by, by_id: it.by_id, act: 'start', queue: [], ready: {}, waiting: [], repeat: '', history: [] })
  const vue = (s) => ({ state: s ?? null, now: iso() })
  const position = (s) => (s.playing ? s.pos + ((Date.now() - Date.parse(s.at)) / 1000) * s.rate : s.pos)
  const poser = (kind, cid, s) => {
    const avant = sessions[kind][cid]
    if (s) { s.rev = Math.max(Date.now(), (avant?.rev ?? 0) + 1); sessions[kind][cid] = s } else delete sessions[kind][cid]
    emettre(kind + '.state', { channel_id: cid, ...vue(s && structuredClone(s)) })
    if (s && s.video !== avant?.video) gens(cid).filter((u) => u !== MOI).forEach((u, i) => dans(0.8 + i * 0.7, () => { const c = sessions[kind][cid]; if (c?.video === s.video) poser(kind, cid, { ...c, ready: { ...c.ready, [u]: true } }) }))
    return null
  }
  const passer = (s, it) => Object.assign(s, { provider: it.provider, video: it.video, meta: it.meta, by: it.by, by_id: it.by_id, pos: 0, playing: true, at: iso(), ready: {}, waiting: [] })
  const enCours = (s) => ({ id: id(), provider: s.provider, video: s.video, meta: s.meta, by: s.by, by_id: s.by_id })
  async function session(m, cid, kind, quoi, qid, corps) {
    const s = sessions[kind][cid] && structuredClone(sessions[kind][cid])
    if (!quoi) {
      if (m === 'GET') return vue(s)
      if (m === 'DELETE') return poser(kind, cid, null)
      const [un, ...suite] = await Promise.all([corps.video, ...(corps.queue ?? [])].map((l) => article(l, MOI, kind)))
      const n = s && un.provider !== 'film' && s.provider !== 'film' ? passer(s, un) : neuf(un, MOI)
      n.queue = [...suite, ...(n.queue ?? [])]
      return poser(kind, cid, n)
    }
    if (!s) return json(404, { error: 'not_found', message: 'Aucune séance en cours.' })
    const pilote = !s.host_only || s.host === MOI
    if (!pilote && quoi !== 'ready' && !(quoi === 'action' && corps.action === 'ended')) return json(403, { error: 'forbidden', message: 'Seul l’hôte pilote la lecture.' })
    if (quoi === 'ready') { s.ready[MOI] = corps.ready; const c = sessions[kind][cid]; c.ready = s.ready; emettre(kind + '.state', { channel_id: cid, ...vue(structuredClone(c)) }); return null }
    if (quoi === 'options') { if (corps.repeat !== undefined) s.repeat = corps.repeat; if (corps.host_only !== undefined) s.host_only = corps.host_only }
    if (quoi === 'queue') {
      if (m === 'POST') s.queue.push(await article(corps.video, MOI, kind))
      if (m === 'PUT') s.queue = corps.ids.map((x) => s.queue.find((q) => q.id === x)).filter(Boolean)
      if (m === 'DELETE') s.queue = s.queue.filter((q) => q.id !== qid)
    }
    if (quoi === 'action') {
      const a = corps.action
      if (a === 'ended') {
        if (corps.rev && corps.rev !== s.rev && corps.rev < s.rev - 1500) return null
        if (s.repeat === 'one') Object.assign(s, { pos: 0, playing: true })
        else {
          s.history.push(enCours(s)); if (s.repeat === 'all') s.queue.push(enCours(s))
          const suivant = s.queue.shift()
          if (!suivant) return poser(kind, cid, null)
          passer(s, suivant)
        }
      } else {
        const p = position(s)
        if (a === 'play' || a === 'pause') Object.assign(s, { playing: a === 'play', pos: corps.position ?? p, waiting: [] })
        if (a === 'seek') s.pos = corps.position ?? p
        if (a === 'rate') Object.assign(s, { pos: p, rate: corps.rate })
        if (a === 'shuffle') { s.pos = p; s.queue.sort(() => Math.random() - 0.5) }
        if (a === 'previous') { const avant = s.history.pop(); if (avant) { s.queue.unshift(enCours(s)); passer(s, avant) } else Object.assign(s, { pos: 0, playing: true }) }
      }
      Object.assign(s, { act: a, by: NOMS[MOI], by_id: MOI, at: iso() })
    }
    return poser(kind, cid, s)
  }

  const parties = {}
  const MOTS = ['maison', 'bateau', 'soleil', 'montagne', 'poisson', 'parapluie', 'vélo', 'cactus', 'fusée']
  const arc = (x, y, r, a, b, n = 24) => Array.from({ length: n + 1 }, (_, i) => { const t = a + ((b - a) * i) / n; return [Math.round(x + r * Math.cos(t)), Math.round(y + r * Math.sin(t))] })
  const DESSINS = {
    maison: [['#101010', 10, [[300, 620], [300, 360], [700, 360], [700, 620], [300, 620]]], ['#c5372f', 10, [[260, 370], [500, 190], [740, 370]]], ['#8a5a3c', 10, [[450, 620], [450, 480], [550, 480], [550, 620]]], ['#4a90d9', 10, [[345, 420], [415, 420], [415, 490], [345, 490], [345, 420]]], ['#2f8a4e', 20, [[60, 640], [300, 632], [600, 640], [940, 630]]], ['#e8c93a', 20, arc(840, 140, 60, 0, 6.3)]],
    soleil: [['#e8c93a', 20, arc(500, 370, 130, 0, 6.3)], ...[0, 1, 2, 3, 4, 5, 6, 7].map((i) => ['#d9822b', 10, [[Math.round(500 + 175 * Math.cos(i * 0.785)), Math.round(370 + 175 * Math.sin(i * 0.785))], [Math.round(500 + 250 * Math.cos(i * 0.785)), Math.round(370 + 250 * Math.sin(i * 0.785))]]])],
    bateau: [['#8a5a3c', 10, [[260, 480], [740, 480], [650, 590], [350, 590], [260, 480]]], ['#101010', 10, [[500, 480], [500, 170]]], ['#c5372f', 10, [[515, 190], [690, 430], [515, 430], [515, 190]]], ['#4a90d9', 20, Array.from({ length: 41 }, (_, i) => [60 + i * 22, Math.round(630 + 18 * Math.sin(i * 0.9))])]],
  }
  for (const d of Object.values(DESSINS)) for (const t of d) t[2] = t[2].map(([x, y]) => [x / 1000, y / 750])
  const reglages = () => ({ rounds: 2, turn_secs: 80, word_choices: 3, max_players: 10, lang: 'fr', custom_only: false, custom_count: 0 })
  const joueur = (u) => ({ id: u, pseudo: NOMS[u], points: 0, turn_points: 0, connected: true, spectator: false, found: false })
  const ouvrir = (cid, hote) => (parties[cid] = { etat: { rev: 1, server_id: BANDE, host: hote, phase: 'lobby', settings: reglages(), players: [], round: 0, drawer: '', deadline: null, mask: '', word_len: 0, reveal: null, reason: '', draw_seq: 0, reports: 0, skip_votes: 0, winners: [] }, traits: [], tour: -1, mot: '', choix: [], minuteurs: [] })
  const dire = (cid) => { const p = parties[cid]; if (p) p.etat.rev++; emettre('draw.state', { channel_id: cid, state: p ? structuredClone(p.etat) : null, now: Date.now() }) }
  const prive = (cid) => { const p = parties[cid], e = p.etat; return e.drawer !== MOI ? {} : e.phase === 'choosing' ? { choices: p.choix } : e.phase === 'drawing' ? { word: p.mot } : {} }
  const secret = (cid) => emettre('draw.private', { channel_id: cid, rev: parties[cid].etat.rev, ...prive(cid) })
  const parole = (cid, u, kind, text) => emettre('draw.chat', { channel_id: cid, kind, from: u, pseudo: NOMS[u], text, at: Date.now() })
  const plus = (p, s, f) => p.minuteurs.push(dans(s, f))
  const vider = (p) => { p.minuteurs.forEach(clearTimeout); p.minuteurs = [] }
  const plat = (s) => s.toLowerCase().normalize('NFD').replace(/[^a-z]/g, '')
  function op(cid, o) { const p = parties[cid]; p.etat.draw_seq++; if (o.op === 'clear') p.traits = []; else if (o.op === 'undo') p.traits.pop(); else { const { op: _, ...t } = o, c = p.traits.find((x) => x.id === t.id); if (c) c.pts.push(...t.pts); else p.traits.push({ ...t, pts: [...t.pts] }) } emettre('draw.ops', { channel_id: cid, seq: p.etat.draw_seq, ops: [o] }) }
  function trouve(cid, u) {
    const p = parties[cid], e = p.etat, j = e.players.find((x) => x.id === u)
    if (!j || j.found || e.phase !== 'drawing' || e.drawer === u) return
    j.found = true; j.turn_points = Math.max(20, 100 - 20 * e.players.filter((x) => x.found).length); j.points += j.turn_points
    parole(cid, u, 'found', '')
    if (e.players.filter((x) => x.connected && x.id !== e.drawer).every((x) => x.found)) finTour(cid, 'all_found'); else dire(cid)
  }
  function finTour(cid, raison) {
    const p = parties[cid], e = p.etat; vider(p)
    const d = e.players.find((x) => x.id === e.drawer), n = e.players.filter((x) => x.found).length
    if (d) { d.turn_points = n * 15; d.points += d.turn_points }
    Object.assign(e, { phase: 'turn_end', reveal: p.mot || null, reason: raison, deadline: Date.now() + 5000 }); dire(cid); plus(p, 5, () => tour(cid))
  }
  function dessiner(cid, mot) {
    const p = parties[cid], e = p.etat; vider(p); p.mot = mot
    Object.assign(e, { phase: 'drawing', mask: [...mot].map(() => '_').join(' '), word_len: mot.length, deadline: Date.now() + e.settings.turn_secs * 1000 }); dire(cid); secret(cid)
    plus(p, e.settings.turn_secs, () => finTour(cid, 'time'))
    const autres = e.players.filter((x) => x.id !== e.drawer && x.id !== MOI && x.connected)
    autres.forEach((x, i) => { plus(p, 7 + i * 6, () => parole(cid, x.id, 'guess', ['un arbre ?', 'une île', 'un château', 'une tente'][i % 4])); plus(p, 24 + i * 17, () => trouve(cid, x.id)) })
    if (e.drawer !== MOI) { let t = 1; for (const [color, size, pts] of DESSINS[mot] ?? DESSINS.maison) { const tid = id(); for (let i = 0; i < pts.length; i += 2) { t += 0.16; plus(p, t, () => op(cid, { op: 'stroke', id: tid, tool: 'pen', color, size, pts: pts.slice(Math.max(0, i - 1), i + 2) })) } t += 0.6 } }
  }
  function tour(cid) {
    const p = parties[cid], e = p.etat, l = e.players.filter((x) => x.connected && !x.spectator); vider(p); p.tour++
    if (p.tour >= l.length * e.settings.rounds) { const m = Math.max(...l.map((x) => x.points)); Object.assign(e, { phase: 'ended', deadline: null, winners: l.filter((x) => x.points === m).map((x) => x.id) }); return dire(cid) }
    p.traits = []; p.mot = ''; p.choix = [...MOTS].sort(() => Math.random() - 0.5).slice(0, e.settings.word_choices)
    e.players.forEach((x) => Object.assign(x, { found: false, turn_points: 0 }))
    Object.assign(e, { phase: 'choosing', round: Math.floor(p.tour / l.length) + 1, drawer: l[p.tour % l.length].id, reveal: null, reason: '', mask: '', reports: 0, skip_votes: 0, draw_seq: 0, deadline: Date.now() + 15000 }); dire(cid); secret(cid)
    if (e.drawer === MOI) plus(p, 15, () => dessiner(cid, p.choix[0])); else plus(p, 2.5, () => dessiner(cid, Object.keys(DESSINS)[p.tour % 3]))
  }
  const lancer = (cid) => { const p = parties[cid]; p.tour = -1; p.etat.players.forEach((x) => (x.points = 0)); tour(cid) }
  function dessin(m, cid, quoi, corps) {
    let p = parties[cid]
    if (!quoi && m === 'GET') return { state: p ? p.etat : null, now: Date.now(), ...(p ? { me: prive(cid), drawing: { seq: p.etat.draw_seq, strokes: p.traits } } : {}) }
    if (!quoi && m === 'PUT') {
      const neuve = !p; p ??= ouvrir(cid, MOI)
      const j = p.etat.players.find((x) => x.id === MOI); if (j) j.connected = true; else p.etat.players.push(joueur(MOI))
      dire(cid)
      if (neuve) (vocal[cid] ?? []).forEach((x, i) => plus(p, 1.5 + i * 1.4, () => { p.etat.players.push(joueur(x.u)); dire(cid) }))
      else if (p.etat.host !== MOI && p.etat.phase === 'lobby') plus(p, 8, () => lancer(cid))
      return null
    }
    if (!p) return json(404, { error: 'not_found', message: 'Aucune partie en cours.' })
    const e = p.etat, hote = e.host === MOI
    if (!quoi && m === 'DELETE') { vider(p); delete parties[cid]; dire(cid) }
    else if (quoi === 'me') { const j = e.players.find((x) => x.id === MOI); if (j) j.connected = false; if (e.drawer === MOI && e.phase !== 'ended') finTour(cid, 'drawer_left'); else dire(cid) }
    else if (quoi === 'settings') { const { custom_words: w, ...r } = corps; Object.assign(e.settings, r, w ? { custom_count: w.length } : {}); dire(cid) }
    else if (quoi === 'start') lancer(cid)
    else if (quoi === 'choose') dessiner(cid, p.choix[corps.index] ?? p.choix[0])
    else if (quoi === 'draw') op(cid, corps)
    else if (quoi === 'guess') { const x = plat(corps.text), mot = plat(p.mot); if (e.phase === 'drawing' && e.drawer !== MOI && x === mot) trouve(cid, MOI); else { parole(cid, MOI, 'guess', corps.text); if (mot && x.length > 2 && (mot.startsWith(x) || x.startsWith(mot))) parole(cid, MOI, 'close', '') } }
    else if (quoi === 'vote') { if (corps.kind === 'kick') e.players = e.players.filter((x) => x.id !== corps.target); if (corps.kind === 'report') e.reports++; if (corps.kind === 'skip') { if (hote) { finTour(cid, 'skipped'); return null } e.skip_votes++ } dire(cid) }
    return null
  }

  async function voixDe(m, cid, reste, corps) {
    const [a, u, b] = reste.split('/')
    if (a === 'token') return { url: 'wss://copie', token: cid, room: cid, max_participants: 10, screen_max_fps: 60, screen_max_height: 2160 }
    if (a === 'draw') return dessin(m, cid, u, corps())
    if (sessions[a]) return session(m, cid, a, u, b, corps())
    if (a === 'screen-preview' && m === 'GET') { const t = toile(u, true); await t.pret; t.peindre(); return new Response(await new Promise((r) => t.c.toBlob(r, 'image/jpeg', 0.8))) }
    if (a === 'participants') {
      const p = vocal[cid]?.find((x) => x.u === u)
      if (p && b === 'mod') { Object.assign(p, corps()); emettre('voice.mod', { channel_id: cid, user_id: u, mic_off: p.mic_off, sound_off: p.sound_off }); salles.forEach((s) => s.couper(u, p.mic_off)) }
      if (p && (b === 'disconnect' || b === 'move')) { vocal[cid] = vocal[cid].filter((x) => x !== p); await bouge(cid, u, false); salles.forEach((s) => s.partir(u)); if (b === 'move') { (vocal[corps().channel_id] ??= []).push(p); await bouge(corps().channel_id, u, true); if (ici === corps().channel_id) salles.forEach((s) => s.arriver(fiche(p))) } }
    }
    return null
  }

  async function lecture(titre) {
    const t = await titreDe(titre), ep = t?.kind === 'episode', d = ep ? 300 : 600, f = ep ? 'episode' : 'film'
    return { stream_id: id(), mode: 'direct', url: `/stream/copie/${f}.mp4`, duration: d, offset: 0, audio_n: 0, audio: [{ n: 0, label: 'Français', language: 'fre', format: 'AAC, stéréo' }, { n: 1, label: 'Anglais', language: 'eng', format: 'AAC, stéréo' }], subtitles: [{ n: 0, label: 'Français', language: 'fre', forced: false, url: '/stream/copie/fr.vtt' }, { n: 1, label: 'Anglais', language: 'eng', forced: false, url: '/stream/copie/en.vtt' }], image_subtitles: 0, qualities: ['original', '480p'], quality: 'original', intro: ep ? { debut: 4, fin: 40 } : null, outro: { debut: d - 25, fin: d }, cache: null, video: { codec: 'h264', copy: true } }
  }

  g.VIVANT = {
    fichier,
    async media(v) {
      const c = /\/music\/cover\/([^/?]+)/.exec(v) ?? /img\.youtube\.com\/vi\/([^/]+)/.exec(v)
      if (c) return photo(somme(c[1]))
      if (enVideo.has(v)) return fichier('film.mp4')
      const s = /\/stream\/copie\/([\w.]+)/.exec(v)
      if (s) return fichier(s[1])
      if (/^https:\/\/(www\.youtube-nocookie\.com|player\.vimeo\.com|www\.dailymotion\.com|player\.twitch\.tv|clips\.twitch\.tv)\//.test(v)) return DOSSIER + 'media/lecteur.html' + new URL(v).search
    },
    async repondre(m, u, corps) {
      const p = u.pathname
      if (u.origin === API) {
        const s = /^\/servers\/([^/]+)\/(voice|watch|music|cinema)$/.exec(p)
        if (s && m === 'GET') {
          if (s[2] === 'voice') { const r = await chercher('GET', u), l = r?.[2] ? JSON.parse(r[2]) : {}; if (s[1] === BANDE) for (const [c, x] of Object.entries(vocal)) l[c] = x.map(participant); if (ici && l[ici]) l[ici].push({ user_id: MOI, pseudo: NOMS[MOI], since: iso() }); return l }
          return s[1] === BANDE ? Object.fromEntries(Object.entries(sessions[s[2]]).map(([c, x]) => [c, vue(x)])) : {}
        }
        const v = /^\/voice\/([^/]+)\/(.+)$/.exec(p)
        if (v) return voixDe(m, v[1], v[2], corps)
        if (p === '/music/search') { const q = plat(u.searchParams.get('q') ?? ''), l = MORCEAUX.filter((x) => plat(x.title + x.artist + x.album).includes(q)); return l.length ? l : MORCEAUX.slice(0, 5) }
        if (p === '/music/resolve') return { title: 'Sel', tracks: MORCEAUX.slice(0, 4) }
      }
      if (u.origin === FILMS && m === 'GET') {
        const f = /^\/titles\/([^/]+)$/.exec(p)
        if (f && !(await tables).r[`GET ${FILMS}${p}`]) { const t = await titreDe(f[1]), l = await lecture(f[1]); if (t) return { audio: l.audio, subtitles: l.subtitles, qualities: l.qualities, ...t } }
      }
      if (u.origin === FILMS && m !== 'GET') {
        const f = /^\/titles\/([^/]+)\/playback$/.exec(p)
        if (f) return lecture(decodeURIComponent(f[1]))
        if (/\/(progress|intro-skipped|outro-skipped)$|^\/streams\//.test(p)) return null
      }
    },
  }

  const image = async (n) => { const i = new Image(); i.src = await photo(n); await i.decode().catch(() => {}); return i }
  function toile(u, ecran) {
    const c = page.createElement('canvas'), n = somme(u); c.width = ecran ? 1280 : 640; c.height = ecran ? 720 : 360
    const x = c.getContext('2d'); let fond
    const pret = image(n).then((i) => (fond = i))
    const couvrir = (a, b, l, h, dx = 0) => { if (!fond?.width) { x.fillStyle = '#4a4650'; return x.fillRect(a, b, l, h) } const k = Math.max(l / fond.width, h / fond.height) * 1.08; x.save(); x.beginPath(); x.rect(a, b, l, h); x.clip(); x.drawImage(fond, a + (l - fond.width * k) / 2 + dx, b + (h - fond.height * k) / 2, fond.width * k, fond.height * k); x.restore() }
    const teinte = n % 360, peau = ['#e8b996', '#c98d66', '#f0cbb0', '#8d5a3c'][n % 4]
    const peindre = () => {
      const t = performance.now() / 1000 + n
      if (ecran) {
        x.fillStyle = '#20222b'; x.fillRect(0, 0, 1280, 720); couvrir(0, 0, 1280, 720)
        x.fillStyle = '#fbfaf7'; x.fillRect(150, 70, 900, 560); x.fillStyle = '#e7e3dc'; x.fillRect(150, 70, 900, 44)
        x.fillStyle = '#22202a'; x.font = '600 20px sans-serif'; x.fillText('Week-end au refuge', 176, 99); x.font = '700 40px sans-serif'; x.fillText('Week-end au refuge', 200, 190)
        couvrir(200, 220, 380, 250); x.fillStyle = '#c9c4bb'
        for (let i = 0; i < 9; i++) x.fillRect(620, 232 + i * 27, 360 - ((i * 53) % 150), 11)
        for (let i = 0; i < 4; i++) x.fillRect(200, 505 + i * 27, 760 - ((i * 97) % 260), 11)
        x.fillStyle = '#11131a'; x.fillRect(0, 676, 1280, 44); for (let i = 0; i < 7; i++) { x.fillStyle = `hsl(${i * 51} 55% 60%)`; x.fillRect(500 + i * 42, 685, 26, 26) }
        const a = 640 + 260 * Math.cos(t / 2.3), b = 380 + 150 * Math.sin(t / 1.7); x.fillStyle = '#fff'; x.strokeStyle = '#111'; x.lineWidth = 2; x.beginPath(); x.moveTo(a, b); x.lineTo(a, b + 26); x.lineTo(a + 7, b + 20); x.lineTo(a + 18, b + 20); x.closePath(); x.fill(); x.stroke()
        return
      }
      x.filter = 'blur(5px) brightness(.8)'; couvrir(-10, -10, 660, 380); x.filter = 'none'
      const dx = 7 * Math.sin(t / 1.9), dy = 4 * Math.sin(t / 1.3), X = 320 + dx, Y = 158 + dy
      x.fillStyle = `hsl(${teinte} 38% 42%)`; x.beginPath(); x.ellipse(X - dx / 2, 372, 150, 118, 0, 0, 7); x.fill()
      x.fillStyle = peau; x.fillRect(X - 24, Y + 48, 48, 54); x.fillStyle = `hsl(${(teinte + 20) % 360} 28% 20%)`; x.beginPath(); x.ellipse(X, Y - 14, 70, 76, 0, 0, 7); x.fill()
      x.fillStyle = peau; x.beginPath(); x.ellipse(X, Y + 6, 56, 68, 0, 0, 7); x.fill()
      x.fillStyle = '#2a2226'; const o = t % 4 < 0.15 ? 1 : 6; for (const s of [-21, 21]) { x.beginPath(); x.ellipse(X + s, Y, 5, o, 0, 0, 7); x.fill() }
      x.strokeStyle = '#7c3f3f'; x.lineWidth = 4; x.lineCap = 'round'; x.beginPath(); x.arc(X, Y + 22, 18, 0.35, 2.8); x.stroke()
    }
    return { c, pret, peindre }
  }
  const image2 = (u, ecran) => { const t = toile(u, ecran); t.peindre(); const i = setInterval(t.peindre, 125), p = t.c.captureStream(8).getVideoTracks()[0], fin = p.stop.bind(p); p.stop = () => { clearInterval(i); fin() }; return p }
  let son
  const voix = (parle = 0.2) => {
    son ??= new AudioContext(); void son.resume().catch(() => {})
    const o = son.createOscillator(), v = son.createGain(), d = son.createMediaStreamDestination(); o.frequency.value = 180; v.gain.value = 0; o.connect(v).connect(d); o.start()
    const p = d.stream.getAudioTracks()[0], fin = p.stop.bind(p); let vif = true
    const suite = () => { if (!vif) return; const on = Math.random() < parle; v.gain.setTargetAtTime(on ? 0.25 : 0, son.currentTime, 0.04); setTimeout(suite, on ? 900 + Math.random() * 2600 : 700 + Math.random() * 2200) }
    suite(); p.stop = () => { vif = false; o.stop(); fin() }
    return p
  }
  g.addEventListener('pointerdown', () => void son?.resume().catch(() => {}), true)

  const natif = navigator.mediaDevices, partage = natif ? 'getDisplayMedia' in natif : !matchMedia('(pointer: coarse)').matches
  const appareils = [['audioinput', 'Micro intégré'], ['audioinput', 'Casque sans fil'], ['audiooutput', 'Haut-parleurs'], ['audiooutput', 'Casque sans fil'], ['videoinput', 'Caméra intégrée']].map(([kind, label], i) => { const o = { kind, label, deviceId: 'copie-' + i, groupId: '' }; return { ...o, toJSON: () => o } })
  const faux = Object.assign(new EventTarget(), {
    enumerateDevices: async () => appareils, getSupportedConstraints: () => ({ deviceId: true, width: true, height: true, frameRate: true, echoCancellation: true, noiseSuppression: true, autoGainControl: true }),
    getUserMedia: async (o) => new MediaStream([...(o.audio ? [voix(0.5)] : []), ...(o.video ? [image2(MOI, false)] : [])]),
    ...(partage ? { getDisplayMedia: async () => new MediaStream([image2(MOI, true)]) } : {}),
  })
  try { Object.defineProperty(navigator, 'mediaDevices', { value: faux, configurable: true }) } catch {}
  const demander = navigator.permissions?.query.bind(navigator.permissions)
  if (demander) navigator.permissions.query = async (o) => (/microphone|camera/.test(o.name) ? Object.assign(new EventTarget(), { state: 'granted', name: o.name, onchange: null }) : demander(o))

  const fiche = (p) => ({ id: p.u, nom: NOMS[p.u], muet: !!p.muet, camera: !!p.camera, ecran: !!p.screen })
  Object.assign(g.VIVANT, {
    MOI, voix, image: image2,
    entrer(cid, salle) { ici = cid; salles.set(cid, salle); void bouge(cid, MOI, true); return (vocal[cid] ?? []).map(fiche) },
    sortir(cid) { if (ici !== cid) return; ici = null; salles.delete(cid); void bouge(cid, MOI, false); const p = parties[cid]; if (p?.etat.players.some((x) => x.id === MOI)) { vider(p); delete parties[cid]; dire(cid); if (cid === JEUX) invitation() } for (const k of Object.keys(sessions)) if (sessions[k][cid]?.host === MOI && !vocal[cid]?.length) poser(k, cid, null) },
    partager: (cid, source, on) => emettre('voice.share', { channel_id: cid, user_id: MOI, source, on }),
    quitter: () => salles.forEach((s) => s.exclure()),
  })

  const invitation = () => { const p = ouvrir(JEUX, JULES); p.etat.players = [JULES, ELISE, HUGO].map(joueur) }
  invitation()
  const seance = async () => { sessions.watch[SALON] = { ...neuf(await article('https://www.youtube.com/watch?v=R6MlUcmOul8', THEO, 'watch'), THEO), pos: 95, queue: [await article('https://www.youtube.com/watch?v=eRsGyueVLvQ', INES, 'watch')], ready: { [THEO]: true, [INES]: true, [MAX]: true } }; poser('watch', SALON, sessions.watch[SALON]) }
  void (async () => {
    const m = await Promise.all([1, 0, 4, 6].map((i, n) => article(`https://music.youtube.com/watch?v=${MORCEAUX[i].id}`, n % 2 ? NORA : LEA, 'music')))
    sessions.music[CALME] = { ...neuf(m[0], LEA), pos: 42, queue: m.slice(1), ready: { [LEA]: true, [NORA]: true } }
    const { r } = await tables, film = Object.entries(r).filter(([k]) => k.startsWith('GET ' + FILMS + '/library')).flatMap(([, v]) => JSON.parse(v[2] || '{}').items ?? []).find((x) => x.kind === 'movie')
    if (film) sessions.cinema[CINE] = { ...neuf(await article('film:' + film.id, SARAH, 'cinema'), SARAH), pos: 130, ready: { [SARAH]: true, [YANIS]: true } }
  })()

  const voir = (s, texte) => [...page.querySelectorAll(s)].find((e) => e.getClientRects().length && (!texte || (e.innerText + ' ' + (e.getAttribute('aria-label') ?? '')).includes(texte)))
  const attendre = async (f, ms = 6000) => { for (const fin = performance.now() + ms; performance.now() < fin; await pause(60)) { const e = f(); if (e) return e } }
  const clic = async (s, texte, ms) => { const e = await attendre(() => voir(s, texte), ms); e?.click(); return !!e }
  const rejoindre = async (cid) => { if (ici !== cid) await clic('.join-go', 'Rejoindre le salon'); await attendre(() => ici === cid && voir('.participants')) }
  const jouer = async () => { await rejoindre(JEUX); await clic('.vc-annonce button', 'Jouer', 2500); await attendre(() => voir('.d2g')) }
  const regler = (f) => { const p = parties[JEUX]; if (!p) return; vider(p); f(p, p.etat); dire(JEUX); secret(JEUX) }
  const points = (e) => e.players.forEach((x, i) => (x.points = [145, 90, 205, 170][i] ?? 60))
  const SCENES = {
    vocal: () => rejoindre(SALON),
    seul: () => rejoindre('660790ca-80e6-49d8-88d6-4f59b406040d'),
    camera: async () => { await rejoindre(SALON); await clic('.vc-bar button, .theater-bar button', 'caméra', 2500) },
    ecran: async () => { await rejoindre(SALON); await clic('.theater-bar button', 'écran', 2500); await clic('dialog button, [role=dialog] button', 'Partager', 3000) },
    cinema: () => rejoindre(CINE),
    musique: () => rejoindre(CALME),
    ensemble: async () => { await rejoindre(SALON); await seance(); await attendre(() => voir('.watch')) },
    dessinAttente: async () => { await jouer(); regler((_p, e) => Object.assign(e, { phase: 'lobby' })) },
    dessinDevine: async () => { await jouer(); regler((p, e) => { points(e); p.tour = 0; p.mot = 'maison'; p.traits = DESSINS.maison.map(([color, size, pts]) => ({ id: id(), tool: 'pen', color, size, pts })); Object.assign(e, { phase: 'drawing', round: 1, drawer: JULES, mask: '_ _ _ _ _ _', word_len: 6, deadline: Date.now() + 62000, draw_seq: 40 }); e.players.find((x) => x.id === ELISE).found = true; plus(p, 62, () => finTour(JEUX, 'time')) }); emettre('draw.ops', { channel_id: JEUX, seq: 99, ops: [] }); parole(JEUX, HUGO, 'guess', 'une cabane ?'); parole(JEUX, ELISE, 'found', '') },
    dessinDessine: async () => { await jouer(); regler((p, e) => { points(e); p.tour = 3; p.traits = []; p.choix = ['bateau', 'cactus', 'vélo']; Object.assign(e, { phase: 'choosing', round: 1, drawer: MOI, deadline: Date.now() + 15000, draw_seq: 0 }) }); dessiner(JEUX, 'bateau') },
    dessinFin: async () => { await jouer(); regler((_p, e) => { points(e); Object.assign(e, { phase: 'ended', deadline: null, winners: [HUGO] }) }) },
  }
  g.VIVANT.scene = (nom) => SCENES[nom]?.()
})()
