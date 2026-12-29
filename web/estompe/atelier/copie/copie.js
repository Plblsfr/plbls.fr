(() => {
  const DATE = 1798454038203
  const g = self, page = g.document
  const DOSSIER = new URL('/atelier/copie/', g.location.origin).href, ICI = DOSSIER + 'donnees/'
  const profil = (page && g.location.search.slice(1)) || 'commun'
  const vrai = g.fetch.bind(g)
  const lire = (f) => vrai(ICI + f).then((r) => r.json())
  const tables = Promise.all([lire('commun.json'), profil === 'commun' ? {} : lire(profil + '.json')]).then(([c, p]) => {
    const chemins = new Map()
    const r = profil === 'connexion' ? p : { ...c, ...p }
    for (const k of Object.keys(r)) { const c = k.split('?')[0]; chemins.set(c, [...(chemins.get(c) ?? []), k]) }
    return { r, chemins }
  })
  const lien = (f) => `${ICI}images/${f}`
  const distant = (u) => /^https?:/.test(u) && new URL(u).origin !== g.location.origin
  const triee = (u) => [...new URLSearchParams(u.search)].sort().map((e) => e.map(encodeURIComponent).join('='))
  async function chercher(methode, u) {
    const { r, chemins } = await tables
    const base = `${methode} ${u.origin}${u.pathname}`, q = triee(u), exact = base + (q.length ? '?' + q.join('&') : '')
    if (r[exact]) return r[exact]
    const proches = (chemins.get(base) ?? []).map((k) => [k, (k.split('?')[1] ?? '').split('&').filter((x) => q.includes(x)).length]).sort((a, b) => b[1] - a[1])
    if (!proches[0] || u.pathname.includes('/wmts')) { (g.MANQUES ??= []).push(exact); return }
    return r[proches[0][0]]
  }
  const json = (statut, o) => new Response(JSON.stringify(o), { status: statut, headers: { 'content-type': 'application/json' } })
  g.fetch = async (q, o = {}) => {
    const u = new URL(q.url ?? String(q), page ? page.baseURI : g.location.href), m = (o.method ?? q.method ?? 'GET').toUpperCase()
    if (!distant(u.href)) return vrai(q, o)
    const v = await g.VIVANT?.repondre(m, u, () => { const b = o.body; try { return typeof b === 'string' ? JSON.parse(b) : {} } catch { return {} } })
    if (v !== undefined) return v instanceof Response ? v : v === null ? new Response(null, { status: 204 }) : json(200, v)
    const r = await chercher(m, u)
    if (!r) return m === 'GET' ? json(profil === 'connexion' ? 401 : 404, { error: 'demo', message: 'Absent de la copie.' }) : json(409, { error: 'demo', message: 'C’est une copie de Plbls : rien n’est envoyé ni enregistré.' })
    const [statut, type, texte, fichier] = r, tetes = type ? { 'content-type': type } : {}
    if (fichier) return new Response(await (await vrai(lien(fichier))).blob(), { status: statut, headers: tetes })
    return new Response(statut === 204 || statut === 304 ? null : texte, { status: statut, headers: tetes })
  }
  if (!page) return

  const service = (port) => `http://localhost:${port}`
  g.__ESTOMPE__ = { copie: true, apiUrl: service(18080), gatewayUrl: service(19000), keycloakIssuer: `${service(19000)}/realms/plbls`, entracteUrl: service(18092), sablierUrl: service(18095), tirelireUrl: service(18096), griffonUrl: service(18098), escaleUrl: service(18099), pelliculeUrl: service(18100), taniereUrl: service(18103), taniereApiUrl: service(18104), webUrl: service(4173), geopfUrl: 'https://data.geopf.fr', fuseau: 'Europe/Paris', capturesMax: 5 }
  const magasin = () => {
    const m = new Map()
    const outils = { getItem: (k) => m.get(String(k)) ?? null, setItem: (k, v) => void m.set(String(k), String(v)), removeItem: (k) => void m.delete(String(k)), clear: () => m.clear(), key: (i) => [...m.keys()][i] ?? null }
    return new Proxy(outils, {
      get: (_, k) => (k === 'length' ? m.size : outils[k] ?? m.get(k)),
      set: (_, k, v) => { m.set(String(k), String(v)); return true },
      deleteProperty: (_, k) => { m.delete(k); return true },
      has: (_, k) => k in outils || m.has(k),
      ownKeys: () => [...m.keys()],
      getOwnPropertyDescriptor: (_, k) => (m.has(k) ? { value: m.get(k), writable: true, enumerable: true, configurable: true } : undefined),
    })
  }
  for (const nom of ['localStorage', 'sessionStorage']) Object.defineProperty(g, nom, { value: magasin(), configurable: true })
  const bases = g.indexedDB
  Object.defineProperty(g, 'indexedDB', { configurable: true, value: { open: (nom, version) => bases.open(`atelier-copie-${nom}`, version), deleteDatabase: (nom) => bases.deleteDatabase(`atelier-copie-${nom}`), cmp: (a, b) => bases.cmp(a, b) } })
  const verrous = navigator.locks
  if (verrous) Object.defineProperty(navigator, 'locks', { configurable: true, value: { request: (nom, ...suite) => verrous.request(`atelier-copie-${nom}`, ...suite), query: () => verrous.query() } })
  Object.defineProperty(g, 'caches', { value: undefined, configurable: true })
  const Ouvrier = g.Worker
  g.Worker = class extends Ouvrier { constructor(adresse, options) { if (/maplibre-gl-worker/.test(adresse)) super(`${DOSSIER}carte.js#${encodeURIComponent(new URL(adresse, page.baseURI).href)}`); else super(adresse, options) } }
  const V = Date, depart = V.now()
  let decalage = 0
  decalage = DATE - depart
  g.Date = class extends V { constructor(...a) { if (a.length) super(...a); else super(V.now() + decalage) } static now() { return V.now() + decalage } }

  const VIDE = 'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7'
  const image = async (v) => { const f = await g.VIVANT?.media(v); if (f) return f; const r = await chercher('GET', new URL(v)); return r?.[3] ? lien(r[3]) : null }
  const attendu = new WeakMap()
  const traduire = (el, v, poser) => {
    v = String(v)
    attendu.set(el, v)
    if (!distant(v)) return poser(v)
    void image(v).then((f) => { if (attendu.get(el) === v) (f || el instanceof HTMLImageElement) && poser(f ?? VIDE) })
  }
  const contexte = HTMLCanvasElement.prototype.getContext
  HTMLCanvasElement.prototype.getContext = function (t, o) { return contexte.call(this, t, /webgl/.test(t) ? { ...o, preserveDrawingBuffer: true } : o) }
  const attribut = Element.prototype.setAttribute
  for (const [C, p] of [[HTMLImageElement, 'src'], [HTMLMediaElement, 'src'], [HTMLSourceElement, 'src'], [HTMLVideoElement, 'poster'], [HTMLIFrameElement, 'src']]) {
    const d = Object.getOwnPropertyDescriptor(C.prototype, p)
    Object.defineProperty(C.prototype, p, { ...d, set(v) { traduire(this, v, (x) => d.set.call(this, x)) } })
  }
  Element.prototype.setAttribute = function (n, v) {
    if (n === 'srcset' && /https?:/.test(v)) return
    if ((n === 'src' || n === 'poster' || (n === 'href' && this.localName === 'image')) && distant(String(v))) return traduire(this, v, (x) => attribut.call(this, n, x))
    attribut.call(this, n, v)
  }
  const fonds = (el) => { const s = el.getAttribute?.('style'); const m = s && /url\(["']?(https?:[^"')]+)["']?\)/.exec(s); if (m && distant(m[1])) void image(m[1]).then((f) => { if (el.getAttribute('style') === s) attribut.call(el, 'style', s.replace(m[1], f ?? VIDE)) }) }
  new MutationObserver((l) => { for (const m of l) { if (m.type === 'attributes') fonds(m.target); for (const n of m.addedNodes) if (n.nodeType === 1) { fonds(n); n.querySelectorAll('[style*="url("]').forEach(fonds) } } }).observe(page, { subtree: true, childList: true, attributes: true, attributeFilter: ['style'] })

  const prises = new Set()
  g.COPIE = { DOSSIER, tables, chercher, lien, json, emettre: (type, data) => prises.forEach((s) => s.recevoir(JSON.stringify({ type, data }))) }
  g.WebSocket = class extends EventTarget {
    static CONNECTING = 0; static OPEN = 1; static CLOSING = 2; static CLOSED = 3
    readyState = 0; bufferedAmount = 0; url; binaryType = 'blob'
    constructor(url) {
      super(); this.url = String(url)
      const temps = /18080/.test(this.url)
      setTimeout(() => {
        if (!temps) { this.readyState = 3; this.dire('error', new Event('error')); this.dire('close', new CloseEvent('close', { code: 1006 })); return }
        this.readyState = 1; prises.add(this); this.dire('open', new Event('open'))
        void lire('trames.json').then((t) => t.forEach((x) => this.recevoir(x)))
      }, 30)
    }
    dire(n, e) { this['on' + n]?.(e); this.dispatchEvent(e) }
    recevoir(t) { if (this.readyState === 1) this.dire('message', new MessageEvent('message', { data: t })) }
    send(t) { const type = /"type":"(\w+)"/.exec(t)?.[1]; if (type === 'ping') this.recevoir('{"type":"pong","data":{}}'); if (type === 'renew') this.recevoir('{"type":"renewed","data":{}}') }
    close(code = 1000) { if (this.readyState === 3) return; this.readyState = 3; prises.delete(this); setTimeout(() => this.dire('close', new CloseEvent('close', { code }))) }
  }
  navigator.sendBeacon = () => true
  try { Object.defineProperty(navigator, 'serviceWorker', { value: undefined, configurable: true }) } catch {}
  g.navigation?.addEventListener('navigate', (e) => { if (e.cancelable && distant(e.destination.url)) e.preventDefault() })
  g.addEventListener('click', (e) => { const a = e.target.closest?.('a[href]'); if (a && !a.getAttribute('href').startsWith('#')) e.preventDefault() }, true)
})()
