import { untrack } from 'svelte'
import { router } from './route.svelte'

export type Places = Map<string, number>
const MAX = 100
const PATIENCE = 10_000
const GESTES = ['wheel', 'touchstart', 'pointerdown', 'keydown'] as const

function memoire<T>(cle: string): Map<string, T> {
  let carte = new Map<string, T>()
  try { carte = new Map(JSON.parse(sessionStorage.getItem(cle) ?? '[]')) } catch { carte = new Map() }
  const enregistrer = () => { try { sessionStorage.setItem(cle, JSON.stringify([...carte].slice(-MAX))) } catch { return } }
  if (typeof window !== 'undefined') {
    window.addEventListener('pagehide', enregistrer)
    document.addEventListener('visibilitychange', () => { if (document.visibilityState === 'hidden') enregistrer() })
  }
  return carte
}

const places: Places = memoire('estompe:places')
export const lectures = memoire<{ id: string; y: number }>('estompe:lectures')

export function garderPlace(cadre: HTMLElement, retenues: Places = places) {
  let arreter: (() => void) | undefined

  function noter() {
    if (arreter) return
    retenues.delete(router.adresse)
    retenues.set(router.adresse, cadre.scrollTop)
  }

  function rendre(cible: number) {
    const fin = performance.now() + PATIENCE
    let image = 0
    let atteinte = false
    const avancer = () => {
      const place = cadre.scrollHeight - cadre.clientHeight
      if (!atteinte || place < cible) cadre.scrollTop = Math.min(cible, place)
      atteinte = place >= cible
      if (performance.now() < fin) image = requestAnimationFrame(avancer)
      else arreter?.()
    }
    arreter = () => {
      arreter = undefined
      cancelAnimationFrame(image)
      for (const g of GESTES) window.removeEventListener(g, arret, true)
    }
    const arret = arreter
    for (const g of GESTES) window.addEventListener(g, arret, { capture: true, passive: true })
    avancer()
  }

  $effect(() => {
    void router.visite
    untrack(() => {
      arreter?.()
      const cible = retenues.get(router.adresse) ?? 0
      if (cible > 0) rendre(cible)
      else cadre.scrollTop = 0
    })
    return () => arreter?.()
  })

  cadre.addEventListener('scroll', noter, { passive: true })
  return { destroy: () => cadre.removeEventListener('scroll', noter) }
}
