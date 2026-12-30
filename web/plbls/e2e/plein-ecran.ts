import type { Page } from '@playwright/test'

export const ecranPlein = (page: Page, attendu: string) => page.evaluate((sel) => {
  const plein = document.fullscreenElement
  const taille = (r: DOMRect) => ({ largeur: Math.round(r.width), hauteur: Math.round(r.height), gauche: Math.round(r.left), haut: Math.round(r.top) })
  const video = plein?.querySelector('video')
  const hors: string[] = []
  for (let x = 1; x < screen.width; x += 40) for (let y = 1; y < screen.height; y += 40) if (!plein?.contains(document.elementFromPoint(x, y))) hors.push(`${x},${y}`)
  return {
    element: plein?.matches(sel) ? sel : plein?.className ?? null,
    ecran: { largeur: screen.width, hauteur: screen.height },
    boite: plein ? taille(plein.getBoundingClientRect()) : null,
    video: video ? taille(video.getBoundingClientRect()) : null,
    image: video ? { largeur: video.videoWidth, hauteur: video.videoHeight } : null,
    hors: hors.slice(0, 5),
  }
}, attendu)
