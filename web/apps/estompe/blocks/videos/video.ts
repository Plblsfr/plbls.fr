import { SvelteMap } from 'svelte/reactivity'
import { api, ApiError } from '../../lib/api'
import { platform } from '../../../../socle/lib/platform'
import { app } from '../../lib/store.svelte'
import type { Attachment } from '../../lib/types'
import { estVideo, prepareUpload, tropLourd } from '../../lib/files'

const MAX_THUMB = 60 * 1024

/** Miniature JPEG de 320 px (64 Ko au plus côté serveur) prise une seconde après le début ; null si le navigateur ne lit pas la vidéo : elle part alors sans. */
export async function videoThumb(file: Blob): Promise<Blob | null> {
  const url = URL.createObjectURL(file)
  try {
    const v = document.createElement('video')
    v.muted = true
    v.preload = 'auto'
    v.src = url
    await new Promise<void>((ok, ko) => { v.onloadeddata = () => ok(); v.onerror = () => ko(new Error('illisible')) })
    v.currentTime = Math.min(1, (v.duration || 0) / 2)
    await new Promise<void>((ok, ko) => { v.onseeked = () => ok(); v.onerror = () => ko(new Error('illisible')) })
    const c = document.createElement('canvas')
    c.width = 320
    c.height = Math.max(1, Math.round((320 * v.videoHeight) / v.videoWidth))
    c.getContext('2d')!.drawImage(v, 0, 0, c.width, c.height)
    const b: Blob | null = await new Promise((r) => c.toBlob(r, 'image/jpeg', 0.7))
    return b && b.size <= MAX_THUMB ? b : null
  } catch {
    return null
  } finally {
    URL.revokeObjectURL(url)
  }
}

const ascii = (b: Uint8Array, at: number, n = 4) => String.fromCharCode(...b.subarray(at, at + n))

/** Type de l'échantillon vidéo d'un `moov` (`avc1`, `hvc1`, `hev1`, `av01`…) ; null s'il n'y a pas de piste vidéo. */
export function codecOfMoov(moov: Uint8Array): string | null {
  for (let i = 0; i + 8 <= moov.length; i++) {
    if (ascii(moov, i) !== 'vide') continue
    for (let j = i; j + 20 <= moov.length; j++) if (ascii(moov, j) === 'stsd') return ascii(moov, j + 16)
    return null
  }
  return null
}

/** Codec vidéo d'un MP4 ; lit seulement les en-têtes des boîtes puis le `moov` (en tête ou en fin de fichier). null si illisible. */
export async function mp4Codec(file: Blob): Promise<string | null> {
  const MAX_MOOV = 16 << 20
  for (let off = 0; off + 8 <= file.size; ) {
    const h = new DataView(await file.slice(off, off + 16).arrayBuffer())
    let size = h.getUint32(0)
    let head = 8
    if (size === 1) { size = Number(h.getBigUint64(8)); head = 16 } else if (size === 0) size = file.size - off
    if (size < head) return null
    if (String.fromCharCode(h.getUint8(4), h.getUint8(5), h.getUint8(6), h.getUint8(7)) === 'moov') {
      return size > MAX_MOOV ? null : codecOfMoov(new Uint8Array(await file.slice(off + head, off + size).arrayBuffer()))
    }
    off += size
  }
  return null
}

/**
 * Envoie une vidéo MP4 ou MOV jointe à un message, avec sa miniature et sa durée (lue par le serveur). Si la plateforme sait convertir (app Windows), un codec autre que
 * H.264 (HEVC, AV1 : souvent illisibles dans un navigateur) est converti d'abord ; sans encodeur, l'original part tel quel.
 */
export async function uploadVideoFile(file: File, onProgress: (sent: number, total: number) => void = (envoye, total) => avancees.set(file, Math.floor((envoye * 100) / total)), signal?: AbortSignal): Promise<Attachment> {
  let blob: Blob = file
  if (platform.toH264 && (await mp4Codec(file)) !== 'avc1') blob = await platform.toH264(file).catch(() => file)
  if (blob.size > app.limits.video) throw refusTaille()
  return api.uploadVideo(blob, file.name, await videoThumb(blob), onProgress, signal)
}

export const avancees = new SvelteMap<File, number>()
const enCours = new WeakMap<File, Promise<Attachment>>()

/** Envoie un fichier (compression des images, vidéo en deux temps) ; lève une erreur si trop gros ou refusé. Un fichier déjà en route n'est jamais envoyé deux fois, sauf avec `neuf`. */
export function uploadAttachment(file: File, neuf = false): Promise<Attachment> {
  const deja = neuf ? undefined : enCours.get(file)
  if (deja) return deja
  const p = televerser(file).catch((e) => { enCours.delete(file); throw e }).finally(() => avancees.delete(file))
  enCours.set(file, p)
  return p
}

async function televerser(file: File): Promise<Attachment> {
  if (estVideo(file)) return uploadVideoFile(file)
  const { blob, name } = await prepareUpload(file)
  if (blob.size > app.limits.file) throw refusTaille()
  return api.upload(blob, name)
}

const refusTaille = () => new ApiError(413, 'file_too_large', tropLourd(app.limits))

export interface Refus { texte: string; definitif: boolean }

export function refusFichier(e: unknown): Refus {
  if (!(e instanceof ApiError) || e.status === 0) return { texte: 'Connexion au serveur impossible.', definitif: false }
  if (e.code === 'file_too_large' || e.code === 'http_413') return { texte: tropLourd(app.limits), definitif: true }
  if (e.status === 429 || e.status >= 500) return { texte: 'Le fichier n’est pas parti.', definitif: false }
  return { texte: e.message, definitif: true }
}
