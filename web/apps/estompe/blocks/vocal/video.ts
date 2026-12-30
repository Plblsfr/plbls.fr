import type { VideoTile } from './voice.svelte'

export function attach(node: HTMLVideoElement, t: VideoTile) {
  let cur = t
  cur.track?.attach(node)
  return {
    update(next: VideoTile) {
      if (next.track === cur.track) return
      cur.track?.detach(node)
      cur = next
      cur.track?.attach(node)
    },
    destroy() { cur.track?.detach(node) },
  }
}

export const pipDispo = () => typeof document !== 'undefined' && !!document.pictureInPictureEnabled

export async function basculerPip(video: HTMLVideoElement) {
  if (document.pictureInPictureElement === video) await document.exitPictureInPicture()
  else await video.requestPictureInPicture()
}

export function suivrePip(video: HTMLVideoElement, change: (actif: boolean) => void) {
  const entre = () => change(true)
  const sort = () => change(false)
  change(document.pictureInPictureElement === video)
  video.addEventListener('enterpictureinpicture', entre)
  video.addEventListener('leavepictureinpicture', sort)
  return () => { video.removeEventListener('enterpictureinpicture', entre); video.removeEventListener('leavepictureinpicture', sort) }
}

const ACTION = 'enterpictureinpicture' as MediaSessionAction
const pile: HTMLVideoElement[] = []

function appliquer() {
  const v = pile.at(-1)
  try { navigator.mediaSession.setActionHandler(ACTION, v ? () => void v.requestPictureInPicture().catch(() => {}) : null) } catch { return }
}

export function pipAuto(video: HTMLVideoElement): () => void {
  if (typeof navigator === 'undefined' || !navigator.mediaSession || !pipDispo()) return () => {}
  pile.push(video)
  appliquer()
  return () => {
    const i = pile.indexOf(video)
    if (i >= 0) pile.splice(i, 1)
    appliquer()
  }
}
