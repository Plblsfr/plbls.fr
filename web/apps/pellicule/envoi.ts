import { ApiError } from '../../socle/http'
import { pelliculeApi, type Media } from './api'
import { empreinte } from './sha256'

export const MORCEAU = 8 << 20
const ESSAIS = 4

const TYPES: Record<string, string> = {
  jpg: 'image/jpeg', jpeg: 'image/jpeg', png: 'image/png', gif: 'image/gif', webp: 'image/webp', heic: 'image/heic', heif: 'image/heif',
  avif: 'image/avif', tif: 'image/tiff', tiff: 'image/tiff', bmp: 'image/bmp', dng: 'image/x-adobe-dng', cr2: 'image/x-canon-cr2',
  cr3: 'image/x-canon-cr3', nef: 'image/x-nikon-nef', arw: 'image/x-sony-arw', raf: 'image/x-fujifilm-raf', rw2: 'image/x-panasonic-rw2',
  orf: 'image/x-olympus-orf', mp4: 'video/mp4', m4v: 'video/mp4', mov: 'video/quicktime', mkv: 'video/x-matroska', webm: 'video/webm',
  '3gp': 'video/3gpp', avi: 'video/x-msvideo',
}

export function typeDe(nom: string, type = ''): string | null {
  const t = type.toLowerCase()
  if ((t.startsWith('image/') || t.startsWith('video/')) && t !== 'image/svg+xml') return t
  return TYPES[nom.split('.').pop()?.toLowerCase() ?? ''] ?? null
}

export type Etat = 'attente' | 'empreinte' | 'envoi' | 'present' | 'fini' | 'erreur'
export interface Suivi { etat: Etat; fait: number; total: number; erreur?: string }

type Api = Pick<typeof pelliculeApi, 'annoncer' | 'morceau' | 'terminer'>

const reseau = (e: unknown) => e instanceof TypeError || (e instanceof ApiError && (e.status === 0 || e.status >= 500))
const pause = (ms: number) => new Promise((r) => setTimeout(r, ms))

export async function envoyer(f: File, suivi: (s: Suivi) => void, api: Api = pelliculeApi, attente = pause): Promise<{ media: Media; doublon: boolean }> {
  const type = typeDe(f.name, f.type)
  if (!type) throw new Error('Format non reconnu : seules les photos et les vidéos sont acceptées.')
  suivi({ etat: 'empreinte', fait: 0, total: f.size })
  const sha256 = await empreinte(f, (n) => suivi({ etat: 'empreinte', fait: n, total: f.size }))
  const a = await api.annoncer({ sha256, name: f.name, size: f.size, type })
  if (a.media) { suivi({ etat: 'present', fait: f.size, total: f.size }); return { media: a.media, doublon: true } }
  if (!a.upload) throw new Error('Réponse inattendue du serveur.')
  const id = a.upload.id
  let offset = a.upload.offset
  let echecs = 0
  while (offset < f.size) {
    suivi({ etat: 'envoi', fait: offset, total: f.size })
    try {
      offset = (await api.morceau(id, offset, f.slice(offset, offset + MORCEAU))).offset
      echecs = 0
    } catch (e) {
      if (e instanceof ApiError && e.code === 'offset' && typeof e.data.offset === 'number') { offset = e.data.offset; continue }
      if (!reseau(e) || ++echecs >= ESSAIS) throw e
      await attente(1000 * 2 ** echecs)
    }
  }
  suivi({ etat: 'envoi', fait: f.size, total: f.size })
  const media = await api.terminer(id)
  suivi({ etat: 'fini', fait: f.size, total: f.size })
  return { media, doublon: false }
}
