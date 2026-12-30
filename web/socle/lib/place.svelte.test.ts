import { flushSync } from 'svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { garderPlace } from './place.svelte'
import { router } from './route.svelte'

function cadreDe(hauteur: number) {
  const cadre = document.createElement('div')
  let haut = 0
  let taille = hauteur
  Object.defineProperties(cadre, {
    clientHeight: { value: 500 },
    scrollHeight: { get: () => taille },
    scrollTop: { get: () => haut, set: (v: number) => { haut = Math.max(0, Math.min(v, taille - 500)); cadre.dispatchEvent(new Event('scroll')) } },
  })
  return { cadre, grandir: (h: number) => { taille = h } }
}

describe('garder sa place', () => {
  let arreter = () => {}
  const poser = (cadre: HTMLElement, memoire: Map<string, number>) => {
    arreter()
    arreter = $effect.root(() => { garderPlace(cadre, memoire) })
    flushSync()
  }
  afterEach(() => arreter())

  it('rend la hauteur de chaque adresse, et ouvre en haut une page jamais vue', () => {
    const memoire = new Map<string, number>()
    const { cadre } = cadreDe(4000)
    router.go('#/films/movies')
    poser(cadre, memoire)
    cadre.scrollTop = 1200
    router.go('#/films/series')
    flushSync()
    expect(cadre.scrollTop).toBe(0)
    router.go('#/films/movies')
    flushSync()
    expect(cadre.scrollTop).toBe(1200)
  })

  it('attend que la liste soit chargée', async () => {
    const memoire = new Map([['#/films/series', 900]])
    const { cadre, grandir } = cadreDe(500)
    router.go('#/films/series')
    poser(cadre, memoire)
    expect(cadre.scrollTop).toBe(0)
    grandir(3000)
    await vi.waitFor(() => expect(cadre.scrollTop).toBe(900))
    expect(memoire.get('#/films/series')).toBe(900)
  })

  it('rend la main dès le premier geste', async () => {
    const memoire = new Map([['#/films/genres', 900]])
    const { cadre, grandir } = cadreDe(500)
    router.go('#/films/genres')
    poser(cadre, memoire)
    window.dispatchEvent(new Event('wheel'))
    grandir(3000)
    await new Promise((r) => setTimeout(r, 60))
    expect(cadre.scrollTop).toBe(0)
  })
})
