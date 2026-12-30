import { computePosition, flip, offset, shift } from '@floating-ui/dom'
import { api } from '../../lib/api'

export const APERCU_COTE = 480
export const APERCU_PREMIER = 3_000
export const APERCU_PERIODE = 15_000
export const APERCU_SURVOL = 300
export const APERCU_RAFRAICHI = 10_000

export function tailleApercu(largeur: number, hauteur: number, cote = APERCU_COTE): { width: number; height: number } | null {
  if (!(largeur > 0) || !(hauteur > 0)) return null
  const k = Math.min(1, cote / Math.max(largeur, hauteur))
  return { width: Math.max(1, Math.round(largeur * k)), height: Math.max(1, Math.round(hauteur * k)) }
}

export function diffuserApercu(channelId: string, piste: () => MediaStreamTrack | undefined): () => void {
  const video = document.createElement('video')
  video.muted = true
  video.playsInline = true
  const toile = document.createElement('canvas')
  let courante: MediaStreamTrack | undefined
  let arrete = false
  const envoyer = async () => {
    const t = piste()
    if (arrete || !t || t.readyState === 'ended') return
    if (t !== courante) {
      courante = t
      video.srcObject = new MediaStream([t])
      await video.play().catch(() => {})
    }
    const taille = video.readyState >= 2 ? tailleApercu(video.videoWidth, video.videoHeight) : null
    const c = taille && toile.getContext('2d')
    if (!taille || !c) return
    toile.width = taille.width
    toile.height = taille.height
    c.drawImage(video, 0, 0, taille.width, taille.height)
    const image = await new Promise<Blob | null>((r) => toile.toBlob(r, 'image/jpeg', 0.72))
    if (image && !arrete) await api.voiceScreenPreview(channelId, image).catch(() => {})
  }
  const premier = setTimeout(() => void envoyer(), APERCU_PREMIER)
  const periode = setInterval(() => void envoyer(), APERCU_PERIODE)
  return () => {
    arrete = true
    clearTimeout(premier)
    clearInterval(periode)
    video.srcObject = null
    void api.voiceScreenPreviewClear(channelId).catch(() => {})
  }
}

export interface CibleApercu { channelId: string; userId: string; pseudo: string; actif: boolean }

export function apercuEcran(node: HTMLElement, cible: CibleApercu) {
  let c = cible
  let carte: HTMLElement | null = null
  let url = ''
  let attente = 0
  let rafraichi = 0
  let tour = 0

  const liberer = () => { if (url) URL.revokeObjectURL(url); url = '' }
  const placer = () => {
    if (!carte) return
    const el = carte
    void computePosition(node, el, { strategy: 'fixed', placement: 'right-start', middleware: [offset(8), flip(), shift({ padding: 8 })] })
      .then(({ x, y }) => { el.style.left = `${x}px`; el.style.top = `${y}px`; el.classList.add('est-placee') })
  }
  const remplir = (image: string) => {
    if (!carte) return
    const legende = document.createElement('span')
    legende.className = 'apercu-ecran__legende'
    legende.textContent = `Écran de ${c.pseudo}`
    if (image) {
      const img = document.createElement('img')
      img.src = image
      img.alt = `Dernière image du partage d'écran de ${c.pseudo}`
      img.addEventListener('load', placer, { once: true })
      carte.replaceChildren(img, legende)
    } else {
      const vide = document.createElement('span')
      vide.className = 'apercu-ecran__vide'
      vide.textContent = 'Aperçu pas encore disponible'
      carte.replaceChildren(vide, legende)
    }
    placer()
  }
  const charger = async () => {
    const mien = tour
    try {
      const u = await api.voiceScreenPreviewUrl(c.channelId, c.userId)
      if (mien !== tour || !carte) return URL.revokeObjectURL(u)
      liberer()
      url = u
      remplir(u)
    } catch {
      if (mien === tour && carte && !url) remplir('')
    }
  }
  const ouvrir = () => {
    if (carte || !c.actif) return
    tour++
    carte = document.createElement('div')
    carte.className = 'apercu-ecran'
    carte.setAttribute('popover', 'manual')
    carte.setAttribute('aria-hidden', 'true')
    document.body.append(carte)
    carte.showPopover?.()
    void charger()
    rafraichi = window.setInterval(() => void charger(), APERCU_RAFRAICHI)
  }
  const fermer = () => {
    clearTimeout(attente)
    clearInterval(rafraichi)
    tour++
    carte?.remove()
    carte = null
    liberer()
  }
  const entrer = (e: PointerEvent) => {
    if (e.pointerType === 'touch' || !c.actif) return
    clearTimeout(attente)
    attente = window.setTimeout(ouvrir, APERCU_SURVOL)
  }
  node.addEventListener('pointerenter', entrer)
  node.addEventListener('pointerleave', fermer)
  node.addEventListener('pointerdown', fermer)
  return {
    update(nouvelle: CibleApercu) {
      const autre = nouvelle.channelId !== c.channelId || nouvelle.userId !== c.userId
      c = nouvelle
      if (!c.actif || autre) fermer()
    },
    destroy() {
      fermer()
      node.removeEventListener('pointerenter', entrer)
      node.removeEventListener('pointerleave', fermer)
      node.removeEventListener('pointerdown', fermer)
    },
  }
}
