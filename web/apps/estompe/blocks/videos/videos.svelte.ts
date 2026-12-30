import { api } from '../../lib/api'
import { messageOf } from '../../../../socle/lib/ui'
import type { VideosBoard } from '../../lib/types'
import { NO_FILTER, type VideoFilter, type VideoSort } from './videos'

type Tri = { filter: VideoFilter; sort: VideoSort; layout: 'grid' | 'list' }

/** Contenu des salons « Vidéos » ouverts (publications, listes, séances), rechargé à chaque évènement `videos.changed`. */
export const ONGLETS_VIDEOS = ['videos', 'lists', 'sessions', 'chat'] as const
export type OngletVideos = (typeof ONGLETS_VIDEOS)[number]

class Videos {
  enLecture = $state('')
  onglets = $state<Record<string, OngletVideos>>({})
  boards = $state<Record<string, VideosBoard>>({})
  erreurs = $state<Record<string, string>>({})
  private tris = $state<Record<string, Tri>>({})
  private loading = new Map<string, Promise<void>>()
  private again = new Set<string>()

  onglet(cid: string, route: { messageId?: string; onglet?: string }): OngletVideos {
    if (route.messageId) return 'chat'
    return ONGLETS_VIDEOS.find((o) => o === route.onglet) ?? this.onglets[cid] ?? 'videos'
  }

  tri(cid: string): Tri {
    this.tris[cid] ??= { filter: { ...NO_FILTER }, sort: 'recent', layout: 'grid' }
    return this.tris[cid]
  }

  load(cid: string): Promise<void> {
    const cur = this.loading.get(cid)
    if (cur) { this.again.add(cid); return cur } // un évènement est arrivé pendant le chargement : on recharge ensuite
    const p = api.videos(cid).then((b) => { this.boards[cid] = b; delete this.erreurs[cid] }).catch((e) => { this.erreurs[cid] = messageOf(e, 'Le reste de Plbls marche. Tout revient ici dès que ça répond.') }).finally(() => {
      this.loading.delete(cid)
      if (this.again.delete(cid)) void this.load(cid)
    })
    this.loading.set(cid, p)
    return p
  }

  /** Évènement reçu : recharge seulement un salon déjà chargé. */
  changed(cid: string) { if (cid in this.boards) void this.load(cid) }

  /** Réaction reçue : met à jour le compte de la carte (le 👍 de la personne aussi). */
  reaction(messageId: string, emoji: string, added: boolean, mine: boolean) {
    for (const b of Object.values(this.boards)) {
      const p = b.posts.find((p) => p.message_id === messageId)
      if (!p) continue
      p.reactions = Math.max(0, p.reactions + (added ? 1 : -1))
      if (mine && emoji === '👍') p.liked = added
    }
  }

  drop(cid: string) { delete this.boards[cid]; delete this.erreurs[cid] }
}
export const videos = new Videos()
