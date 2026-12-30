import { api, ApiError } from '../../lib/api'
import { hrefs, router } from '../../../../socle/lib/route.svelte'
import { app } from '../../lib/store.svelte'
import type { SessionKind } from '../../lib/types'
import { salonDuFilm } from '../regarder-ensemble/watch'
import { voice } from '../vocal/voice.svelte'

async function entrer(serverId: string, salon: string, kind: SessionKind) {
  if (voice.channelId !== salon || voice.state === 'idle') await voice.join(salon, { muet: true })
  if (voice.channelId !== salon || voice.state === 'idle') throw new ApiError(409, 'voice_failed', voice.error || 'Connexion au vocal impossible.')
  if (kind !== 'music') voice.grand = salon
  voice.vue = { salon, type: kind }
  router.go(hrefs.channel(serverId, salon))
}

/** « Regarder ensemble » (ou « Écouter ensemble », `kind` music) dans un salon vocal : on le rejoint au besoin, micro coupé, puis la première vidéo est lue et les suivantes forment la file. */
export async function startWatching(serverId: string, salon: string, links: string[], kind: SessionKind = 'watch') {
  await entrer(serverId, salon, kind)
  await api.watchStart(salon, links[0], links.slice(1, 50), kind)
}

/** « Rejoindre » une séance en cours : on entre micro coupé, la session s'affiche en grand. */
export const joinSession = entrer

export async function ajouterALaSuite(serverId: string, salon: string, links: string[], kind: SessionKind) {
  await entrer(serverId, salon, kind)
  for (const l of links) await api.watchEnqueue(salon, l, kind)
}

export function seanceDuFilm(ids: string[]): { film: string; libelle: string } {
  const salon = salonDuFilm(app.cinema, ids, (id) => app.can(app.channel(id)?.server.id, 'connect', id))
  if (!salon) return { film: ids[0], libelle: 'Regarder ensemble' }
  const { video, host } = app.cinema[salon].state
  const nom = host === app.meId ? '' : app.voice[salon]?.find((p) => p.user_id === host)?.pseudo
  return { film: video, libelle: `Rejoindre la séance${nom ? ` ${de(nom)}` : ''}` }
}

const de = (nom: string) => (/^[aeiouyhàâäéèêëîïôöùûü]/i.test(nom) ? `d’${nom}` : `de ${nom}`)
