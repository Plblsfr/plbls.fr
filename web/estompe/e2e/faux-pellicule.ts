import type { Page, Route } from '@playwright/test'
import { createHash } from 'node:crypto'
import { simuler } from './faux-sablier'
import type { Album, Media, Partage } from '../src/sections/pellicule/api'

export const PELLICULE = 'http://pellicule.test'
export const PORT = 4179

const TEINTES = ['#c0392b', '#2980b9', '#27ae60', '#8e44ad', '#d35400', '#16a085', '#7f8c8d']
const svg = (i: number) => `<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256"><rect width="256" height="256" fill="${TEINTES[i % TEINTES.length]}"/><text x="128" y="140" font-size="48" text-anchor="middle" fill="#fff">${i}</text></svg>`

function media(i: number, taken_at: string, plus: Partial<Media> = {}): Media {
  return {
    id: `m${String(i).padStart(3, '0')}`, owner: 'kc-moi', sha256: createHash('sha256').update(String(i)).digest('hex'), name: `IMG_${1000 + i}.jpg`, type: 'image/jpeg', kind: 'photo', size: 2_400_000 + i,
    width: 4032, height: 3024, duration_ms: null, taken_at, latitude: null, longitude: null, camera: 'Pixel 8', device: null, source_id: null, favorite: false, archived: false, rotation: 0,
    state: 'ready', thumbnail: true, preview: true, playable: false, revision: i, created_at: taken_at, deleted_at: null, ...plus,
  }
}

export { media as fauxMedia }

export function serveurPellicule() {
  const medias: Media[] = []
  for (let i = 0; i < 14; i++) medias.push(media(i, `2026-12-${String(18 - Math.floor(i / 4)).padStart(2, '0')}T${String(20 - (i % 4)).padStart(2, '0')}:00:00Z`))
  medias.push(media(14, '2026-11-02T10:00:00Z', { kind: 'video', type: 'video/mp4', name: 'VID_1.mp4', duration_ms: 75_000, playable: true }))
  return {
    acces: true,
    medias,
    albums: [] as (Album & { ids: string[]; partages: Partage[] })[],
    envois: new Map<string, { sha256: string; name: string; size: number; type: string; recu: number }>(),
    morceaux: [] as number[],
    personnes: [{ id: 'p1', name: null as string | null, ids: ['m000', 'm004'], hidden: false }, { id: 'p2', name: 'Tom' as string | null, ids: ['m004', 'm007'], hidden: false }, { id: 'p3', name: null as string | null, ids: ['m009'], hidden: false }],
    photo: null as Buffer | null,
    retouches: new Map<string, { edits: Record<string, unknown>; image: Buffer }>(),
    souvenirs: [media(90, '2025-12-18T09:00:00Z', { name: 'IMG_NOEL.jpg' })],
  }
}
export type Pellicule = ReturnType<typeof serveurPellicule>

export async function simulerPellicule(page: Page, srv: Pellicule = serveurPellicule()) {
  await page.clock.setFixedTime(new Date('2026-12-18T22:00:00Z'))
  await simuler(page, { acces: false }, undefined, PORT)
  const origine = `http://localhost:${PORT}`
  const cors = { 'access-control-allow-origin': origine, 'access-control-allow-credentials': 'true' }
  const json = (route: Route, body: unknown, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(body), headers: cors })
  const vide = (route: Route) => route.fulfill({ status: 204, headers: cors })
  const vueAlbum = (a: Pellicule['albums'][number]): Album => ({ id: a.id, owner: a.owner, name: a.name, cover_id: a.cover_id ?? a.ids[0] ?? null, count: a.ids.length, role: a.role, created_at: a.created_at, updated_at: a.updated_at })
  await page.route(`${PELLICULE}/**`, async (route) => {
    const req = route.request()
    const methode = req.method()
    if (methode === 'OPTIONS') return route.fulfill({ status: 204, headers: { ...cors, 'access-control-allow-headers': '*', 'access-control-allow-methods': '*' } })
    const url = new URL(req.url())
    const p = url.pathname
    const corps = () => (req.postDataJSON() ?? {}) as Record<string, unknown>
    if (p === '/me') return json(route, { sub: 'kc-moi', name: 'Camille', email: '', permissions: { access: srv.acces } })
    if (!srv.acces) return json(route, { error: 'forbidden', message: 'permission pellicule:access manquante' }, 403)
    if (p === '/media' && methode === 'GET') {
      const f = url.searchParams.get('filter')
      const q = url.searchParams.get('q')?.toLowerCase()
      const pers = url.searchParams.get('person')?.split(',').map((i) => srv.personnes.find((x) => x.id === i)?.ids ?? [])
      const vis = url.searchParams.get('faces')
      const nb = (id: string) => srv.personnes.filter((x) => x.ids.includes(id)).length
      const l = srv.medias.filter((m) => (!q || m.name.toLowerCase().includes(q) || m.camera?.toLowerCase().includes(q)) && (!pers || pers.every((ids) => ids.includes(m.id))) && (!vis || (vis === 'solo' ? nb(m.id) === 1 : nb(m.id) >= 2))).filter((m) => (f === 'trash' ? !!m.deleted_at : !m.deleted_at && (f === 'favorites' ? m.favorite : f === 'archive' ? m.archived : !m.archived)))
      l.sort((a, b) => (a.taken_at < b.taken_at ? 1 : -1))
      const debut = Number(url.searchParams.get('cursor') ?? 0)
      const page = l.slice(debut, debut + 10)
      return json(route, { media: page, next: debut + 10 < l.length ? String(debut + 10) : null })
    }
    if (p === '/processing') { const n = srv.medias.filter((m) => m.state === 'processing').length; return json(route, { remaining: n, queue: n, eta_seconds: n ? n * 30 : null }) }
    if (p === '/timeline') {
      const n = new Map<string, number>()
      for (const m of srv.medias) if (!m.deleted_at && !m.archived) n.set(m.taken_at.slice(0, 7), (n.get(m.taken_at.slice(0, 7)) ?? 0) + 1)
      return json(route, { months: [...n].sort((a, b) => (a[0] < b[0] ? 1 : -1)).map(([month, count]) => ({ month, count })) })
    }
    if (p === '/memories') return json(route, { media: srv.souvenirs })
    if (p === '/places') return json(route, { places: [] })
    if (p === '/people') { const cachees = url.searchParams.get('hidden') === 'true'; return json(route, { people: srv.personnes.filter((x) => x.hidden === cachees).map((x) => ({ id: x.id, name: x.name, count: x.ids.length, cover_id: x.ids[0], cover_box: [0.3, 0.2, 0.3, 0.4], hidden: x.hidden })) }) }
    const fus = /^\/people\/([^/]+)\/merge$/.exec(p)
    if (fus) { const x = srv.personnes.find((y) => y.id === fus[1])!; const d = srv.personnes.find((y) => y.id === (corps() as { into: string }).into)!; d.ids = [...new Set([...d.ids, ...x.ids])]; srv.personnes = srv.personnes.filter((y) => y !== x); return route.fulfill({ status: 204 }) }
    const pers = /^\/people\/([^/]+)$/.exec(p)
    if (pers && methode === 'PATCH') { const x = srv.personnes.find((y) => y.id === pers[1])!; const c = corps() as { name?: string | null; hidden?: boolean }; if ('name' in c) x.name = c.name ?? null; if (c.hidden !== undefined) x.hidden = c.hidden; return json(route, { id: x.id, name: x.name, hidden: x.hidden }) }
    const ana = /^\/media\/([^/]+)\/analysis$/.exec(p)
    if (ana) return json(route, { labels: ['chat', 'canapé'], faces: srv.personnes.filter((x) => x.ids.includes(ana[1])).map((x) => ({ person_id: x.id, name: x.name, box: [0.3, 0.2, 0.3, 0.4] })) })
    const ret = /^\/media\/([^/]+)\/edits$/.exec(p)
    if (ret) {
      const m = srv.medias.find((x) => x.id === ret[1])!
      if (methode === 'GET') return json(route, { edits: srv.retouches.get(m.id)?.edits ?? m.edits ?? null })
      const c = corps() as { edits: Record<string, unknown>; rotation: Media['rotation']; image: string }
      srv.retouches.set(m.id, { edits: c.edits, image: Buffer.from(c.image, 'base64') })
      const { strokes: _s, notes: _n, ...edits } = c.edits
      Object.assign(m, { edits, rotation: c.rotation, rendered: `r${srv.retouches.size}-${c.image.length}` })
      return json(route, m)
    }
    const rendu = /^\/media\/([^/]+)\/edited(\/thumbnail)?$/.exec(p)
    if (rendu) return route.fulfill({ status: 200, contentType: 'image/webp', body: srv.retouches.get(rendu[1])!.image, headers: cors })
    const fichier = /^\/media\/([^/]+)\/(thumbnail|preview|original|video)$/.exec(p)
    if (fichier) {
      const i = srv.medias.findIndex((m) => m.id === fichier[1])
      if (srv.photo) return route.fulfill({ status: 200, contentType: 'image/jpeg', body: srv.photo, headers: cors })
      return route.fulfill({ status: 200, contentType: 'image/svg+xml', body: svg(i), headers: cors })
    }
    const un = /^\/media\/([^/]+)(\/restore)?$/.exec(p)
    if (un) {
      const m = srv.medias.find((x) => x.id === un[1])
      if (!m) return json(route, { error: 'not_found', message: 'introuvable' }, 404)
      if (methode === 'PATCH') { const c = corps(); Object.assign(m, c, 'edits' in c ? { rendered: null } : {}) }
      if (methode === 'DELETE') { if (m.deleted_at) srv.medias = srv.medias.filter((x) => x !== m); else m.deleted_at = '2026-12-18T12:00:00Z'; return vide(route) }
      if (un[2]) m.deleted_at = null
      return json(route, m)
    }
    if (p === '/trash' && methode === 'DELETE') {
      const n = srv.medias.filter((m) => m.deleted_at).length
      srv.medias.splice(0, srv.medias.length, ...srv.medias.filter((m) => !m.deleted_at))
      return json(route, { deleted: n })
    }
    if (p === '/uploads' && methode === 'POST') {
      const a = corps() as { sha256: string; name: string; size: number; type: string }
      const deja = srv.medias.find((m) => m.sha256 === a.sha256)
      if (deja) return json(route, { media: deja, upload: null })
      const id = `u${srv.envois.size + 1}`
      srv.envois.set(id, { ...a, recu: 0 })
      return json(route, { media: null, upload: { id, size: a.size, offset: 0 } })
    }
    const envoi = /^\/uploads\/([^/]+)(\/complete)?$/.exec(p)
    if (envoi) {
      const e = srv.envois.get(envoi[1])!
      if (!envoi[2]) {
        const n = req.postDataBuffer()?.length ?? 0
        srv.morceaux.push(n)
        e.recu += n
        return json(route, { id: envoi[1], size: e.size, offset: e.recu })
      }
      const m = media(srv.medias.length, '2026-12-18T21:30:00Z', { name: e.name, sha256: e.sha256, size: e.size, type: e.type, state: 'processing', thumbnail: false, preview: false })
      srv.medias.push(m)
      return json(route, m)
    }
    if (p === '/albums' && methode === 'GET') return json(route, srv.albums.map(vueAlbum))
    if (p === '/albums' && methode === 'POST') {
      const c = corps() as { id: string; name: string }
      const a = { id: c.id, owner: 'kc-moi', name: c.name, cover_id: null, count: 0, role: 'owner' as const, created_at: '2026-12-18T12:00:00Z', updated_at: '2026-12-18T12:00:00Z', ids: [], partages: [] }
      srv.albums.push(a)
      return json(route, vueAlbum(a), 201)
    }
    const alb = /^\/albums\/([^/]+)(\/media|\/shares)?(?:\/([^/]+))?$/.exec(p)
    if (alb) {
      const a = srv.albums.find((x) => x.id === alb[1])
      if (!a) return json(route, { error: 'not_found', message: 'introuvable' }, 404)
      if (alb[2] === '/media' && methode === 'POST') { const ids = (corps() as { ids: string[] }).ids.filter((x) => !a.ids.includes(x)); a.ids.push(...ids); return json(route, { added: ids.length }) }
      if (alb[2] === '/media' && methode === 'DELETE') { a.ids = a.ids.filter((x) => x !== alb[3]); return vide(route) }
      if (alb[2] === '/shares' && methode === 'POST') {
        const c = corps() as { email: string; role: 'read' | 'add' }
        const s = { id: `s${a.partages.length + 1}`, email: c.email, role: c.role, created_at: '2026-12-18T12:00:00Z' }
        a.partages.push(s)
        return json(route, s, 201)
      }
      if (alb[2] === '/shares' && methode === 'DELETE') { a.partages = a.partages.filter((x) => x.id !== alb[3]); return vide(route) }
      if (methode === 'PATCH') { Object.assign(a, corps()); return json(route, vueAlbum(a)) }
      if (methode === 'DELETE') { srv.albums = srv.albums.filter((x) => x !== a); return vide(route) }
      return json(route, { album: vueAlbum(a), media: srv.medias.filter((m) => a.ids.includes(m.id)), shares: a.partages })
    }
    return json(route, { error: 'not_found', message: 'introuvable' }, 404)
  })
  return srv
}
