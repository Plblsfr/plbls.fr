import type { IconName } from '@plbls/ui-svelte'
import { filmsApi } from './api'
import { platform } from './platform'
import { hrefs, router } from './route.svelte'
import { classer, rang, trier } from './search'
import { app } from './store.svelte'
import { voyagesApi } from '../sections/escale/api'
import { griffon } from '../sections/griffon/griffon.svelte'
import { hrefNote } from '../sections/griffon/vues'
import { pelliculeApi } from '../sections/pellicule/api'
import { regieApi } from '../sections/regie/regie'
import { sablierApi } from '../sections/sablier/sablier'
import { tirelireApi, type Operation } from '../sections/tirelire/api'
import { dateCourte, montant } from '../sections/tirelire/formats'
import { hrefCategorie, hrefMois } from '../sections/tirelire/vues'

export const CONTENUS_MAX = 5

export interface Contenu { id: string; titre: string; detail?: string; mots?: string; ouvrir(): void }
export interface Groupe { id: string; titre: string; icone: IconName; q: string; items: Contenu[] }
export type Source = { id: string; titre: string; icone: IconName } & ({ lire(): Promise<Contenu[]> } | { chercher(q: string): Promise<Contenu[]> })

const autour = (extrait: string) => extrait.slice(extrait.lastIndexOf(' ', extrait.indexOf('\ue000') - 12) + 1).replace(/[\ue000\ue001]/g, '').trim()
const vers = (href: string) => () => router.go(href)
const depense = (o: Operation) => (o.category || o.direction === 'debit' ? hrefCategorie(o.category ?? 'a_confirmer', o.counted_date) : hrefMois(o.counted_date))

export function sources(): Source[] {
  const liste: (Source | false)[] = [
    app.griffon && { id: 'notes', titre: 'Notes', icone: 'notes', chercher: async (q) => (await griffon.chercher(q)).resultats.map((n) => ({ id: n.id, titre: n.title || 'Sans titre', detail: rang(q, n.title) < 0 ? autour(n.snippet) : undefined, ouvrir: vers(hrefNote(n.id)) })) },
    app.pellicule && { id: 'albums', titre: 'Albums', icone: 'pellicule', lire: async () => (await pelliculeApi.albums()).map((a) => ({ id: a.id, titre: a.name, detail: `${a.count} photo${a.count > 1 ? 's' : ''}`, ouvrir: vers(hrefs.pellicule('album', a.id)) })) },
    app.escale && { id: 'voyages', titre: 'Voyages', icone: 'voyages', lire: async () => (await voyagesApi.liste()).map((v) => ({ id: v.id, titre: v.titre, detail: v.lieux?.join(', '), mots: v.lieux?.join(' '), ouvrir: vers(hrefs.voyages('v', v.id)) })) },
    app.movies && { id: 'films', titre: 'Films et séries', icone: 'entracte', chercher: async (q) => (await filmsApi.library({ q, limit: String(CONTENUS_MAX) })).items.map((f) => ({ id: f.id, titre: f.series_title ?? f.title, detail: [f.kind === 'movie' ? 'Film' : 'Série', f.year].filter(Boolean).join(' · '), ouvrir: vers(hrefs.films('item', f.id)) })) },
    app.tirelire && { id: 'depenses', titre: 'Dépenses', icone: 'comptes', chercher: async (q) => (await tirelireApi.chercher(q)).map((o) => ({ id: String(o.id), titre: o.merchant_name ?? o.label, detail: `${dateCourte(o.counted_date)} · ${montant(o.amount, o.direction)}`, ouvrir: vers(depense(o)) })) },
    app.stats && { id: 'trophees', titre: 'Trophées', icone: 'trophee', lire: async () => { const t = await sablierApi.trophees(); return [...new Map([...t.in_progress.map((x) => ({ x, detail: 'En cours' })), ...t.unlocked.map((x) => ({ x, detail: 'Gagné' }))].map((e) => [e.x.key, e])).values()].map(({ x, detail }) => ({ id: x.key, titre: x.name, detail, ouvrir: vers(`${hrefs.stats('trophees')}?q=${encodeURIComponent(x.name)}`) })) } },
    app.regie && { id: 'telechargements', titre: 'Téléchargements', icone: 'regie', lire: async () => ((await regieApi.downloads()).torrents ?? []).map((t) => ({ id: t.hash, titre: t.title?.title ?? t.name, mots: t.name, ouvrir: vers(hrefs.regie('downloads')) })) },
    ...platform.spaces.map((e): Source | false => !!e.contenus && e.visible() && { id: e.id, titre: e.title, icone: e.icon, lire: e.contenus }),
  ]
  return liste.filter((s) => !!s)
}

export const correspond = (c: Contenu, q: string) => rang(q, c.titre, c.mots) >= 0

export function chercheur(depuis: readonly Source[]) {
  const listes = new Map<string, Promise<Contenu[]>>()
  let tour = 0

  function lire(s: Source & { lire(): Promise<Contenu[]> }) {
    const deja = listes.get(s.id)
    if (deja) return deja
    const p = s.lire()
    listes.set(s.id, p)
    p.catch(() => listes.delete(s.id))
    return p
  }

  const trouver = async (s: Source, q: string) =>
    'lire' in s ? classer(await lire(s), q, (c) => [c.titre, c.mots]) : trier(await s.chercher(q), q, (c) => [c.titre, c.mots])

  return {
    chercher(q: string, recevoir: (g: Groupe) => void) {
      const mien = ++tour
      for (const s of depuis) {
        void trouver(s, q).catch(() => []).then((items) => {
          if (mien === tour) recevoir({ id: s.id, titre: s.titre, icone: s.icone, q, items: items.slice(0, CONTENUS_MAX) })
        })
      }
      return depuis.length
    },
    ranger: (groupes: Groupe[]) => depuis.flatMap((s) => groupes.filter((g) => g.id === s.id)),
    annuler() { tour++ },
  }
}
