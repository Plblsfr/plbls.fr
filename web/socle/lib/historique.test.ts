import { fermableParRetour, nombreOuvertes } from '@plbls/ui-svelte'
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest'
import { hrefs, router } from './route.svelte'

const etape = () => (history.state as { etape: { i: number; couche: number } }).etape
const pose = () => vi.waitFor(() => expect(etape().couche).toBe(nombreOuvertes()))
const reculer = async (n = -1) => {
  const arrive = new Promise((r) => window.addEventListener('popstate', r, { once: true }))
  history.go(n)
  await arrive
  await pose()
}

function ouvrir(nom: string, journal: string[]) {
  const retirer = fermableParRetour(() => { journal.push(nom); retirer() })
  return retirer
}

describe("Retour ferme la dernière chose ouverte", () => {
  let depart = 0
  let numero = 0
  const page = () => `#/dm/${++numero}`
  const nouvelle = () => { const p = page(); router.go(p); depart = etape().i; return p }

  beforeAll(() => router.historique.suivreFenetres())
  afterEach(async () => {
    router.go('#/')
    await pose()
    expect(nombreOuvertes()).toBe(0)
  })

  it('ferme une fenêtre et laisse la page en place', async () => {
    const p = nouvelle()
    const journal: string[] = []
    ouvrir('photo', journal)
    await pose()
    expect(etape().i).toBe(depart + 1)
    await reculer()
    expect(journal).toEqual(['photo'])
    expect(location.hash).toBe(p)
    expect(etape()).toMatchObject({ i: depart, couche: 0 })
  })

  it('ne laisse pas d’étape morte après la croix, Échap ou un choix', async () => {
    const avant = nouvelle()
    nouvelle()
    const fermer = ouvrir('menu', [])
    await pose()
    fermer()
    await pose()
    expect(etape().i).toBe(depart)
    await reculer()
    expect(location.hash).toBe(avant)
  })

  it('ferme deux choses l’une après l’autre, puis change de page', async () => {
    const avant = nouvelle()
    const p = nouvelle()
    const journal: string[] = []
    ouvrir('fenêtre', journal)
    ouvrir('question', journal)
    await pose()
    await reculer()
    expect(journal).toEqual(['question'])
    await reculer()
    expect(journal).toEqual(['question', 'fenêtre'])
    expect(location.hash).toBe(p)
    await reculer()
    expect(location.hash).toBe(avant)
  })

  it('un seul appui sur Retour ne ferme qu’une chose, même s’il saute plusieurs étapes', async () => {
    nouvelle()
    const journal: string[] = []
    ouvrir('fenêtre', journal)
    ouvrir('question', journal)
    await pose()
    await reculer(-2)
    expect(journal).toEqual(['question'])
    expect(etape()).toMatchObject({ i: depart + 1, couche: 1 })
  })

  it('garde ouverte une fenêtre qui pose une question avant de se fermer', async () => {
    const p = nouvelle()
    const journal: string[] = []
    const fermer = fermableParRetour(() => { ouvrir('question', journal) })
    await pose()
    await reculer()
    expect(nombreOuvertes()).toBe(2)
    expect(location.hash).toBe(p)
    await reculer()
    expect(journal).toEqual(['question'])
    fermer()
  })

  it('un changement de page ferme tout et prend la place de la fenêtre', async () => {
    const p = nouvelle()
    const journal: string[] = []
    ouvrir('recherche', journal)
    await pose()
    const suivante = page()
    router.go(suivante)
    await vi.waitFor(() => expect(journal).toEqual(['recherche']))
    await pose()
    expect(etape()).toMatchObject({ i: depart + 1, couche: 0 })
    await reculer()
    expect(location.hash).toBe(p)
    await reculer(1)
    expect(location.hash).toBe(suivante)
  })

  it('traverse sans arrêt les étapes de deux fenêtres quittées par un lien', async () => {
    const p = nouvelle()
    ouvrir('menu', [])
    ouvrir('fenêtre', [])
    await pose()
    router.go(page())
    await pose()
    await reculer()
    await vi.waitFor(() => expect(etape()).toMatchObject({ i: depart, couche: 0 }))
    expect(location.hash).toBe(p)
  })

  it('un lien hors du routeur ferme aussi les fenêtres', async () => {
    const p = nouvelle()
    const journal: string[] = []
    ouvrir('photo', journal)
    await pose()
    location.hash = page()
    await vi.waitFor(() => expect(journal).toEqual(['photo']))
    await pose()
    expect(router.adresse).toBe(location.hash)
    await reculer()
    await vi.waitFor(() => expect(etape()).toMatchObject({ i: depart, couche: 0 }))
    expect(location.hash).toBe(p)
  })

  it('avancer vers une étape de fenêtre fermée ramène à la page', async () => {
    const p = nouvelle()
    ouvrir('photo', [])
    await pose()
    await reculer()
    const arrive = new Promise((r) => window.addEventListener('popstate', () => r(etape().i), { once: true }))
    history.go(1)
    expect(await arrive).toBe(depart + 1)
    await vi.waitFor(() => expect(etape()).toMatchObject({ i: depart, couche: 0 }))
    expect(location.hash).toBe(p)
  })

  it('un filtre changé fenêtre ouverte reste après sa fermeture', async () => {
    const p = nouvelle()
    const fermer = ouvrir('menu', [])
    await pose()
    router.regler({ tri: 'titre' })
    fermer()
    await pose()
    expect(location.hash).toBe(`${p}?tri=titre`)
    ouvrir('menu', [])
    await pose()
    router.regler({ tri: '' })
    await reculer()
    expect(location.hash).toBe(p)
    expect(router.parametre('tri')).toBe('')
  })

  it('naviguer juste après avoir fermé ne perd ni la page ni l’étape', async () => {
    const p = nouvelle()
    const fermer = ouvrir('fenêtre', [])
    await pose()
    fermer()
    await new Promise((r) => setTimeout(r))
    const suivante = page()
    router.go(suivante)
    expect(router.adresse).toBe(suivante)
    await vi.waitFor(() => expect(location.hash).toBe(suivante))
    await pose()
    await reculer()
    expect(location.hash).toBe(p)
  })

  it('quitter le site attend que l’étape de la fenêtre soit retirée', async () => {
    nouvelle()
    const fermer = ouvrir('menu', [])
    await pose()
    fermer()
    const couche = await new Promise((r) => router.historique.partir(() => r(etape().couche)))
    expect(couche).toBe(0)
    expect(etape().i).toBe(depart)
  })

  it('quitter les réglages ramène à la page d’avant, quelles que soient les pages vues', async () => {
    const p = nouvelle()
    router.go(hrefs.parametres())
    router.go(hrefs.parametres('voice'))
    expect(router.page).toMatchObject({ name: 'dm' })
    const arrive = new Promise((r) => window.addEventListener('popstate', r, { once: true }))
    router.quitterAnnexe('#/')
    await arrive
    expect(location.hash).toBe(p)
    expect(etape().i).toBe(depart)
  })

  it('remonter à une liste rend celle d’où l’on vient, avec son filtre', async () => {
    nouvelle()
    router.go('#/films/admin?q=phare')
    router.go('#/films/admin/radarr/12')
    const arrive = new Promise((r) => window.addEventListener('popstate', r, { once: true }))
    router.remonter('#/films/admin')
    await arrive
    expect(location.hash).toBe('#/films/admin?q=phare')
    router.go('#/films/admin/radarr/12')
    router.go('#/films/admin/radarr/13')
    router.remonter('#/films/admin')
    expect(location.hash).toBe('#/films/admin')
  })

  it('rechargée fenêtre ouverte, la page ne garde pas l’étape de la fenêtre', async () => {
    const p = nouvelle()
    ouvrir('photo', [])
    await pose()
    const ici = etape().i
    vi.resetModules()
    const { Historique } = await import('./historique')
    new Historique(() => {}).suivreFenetres()
    await vi.waitFor(() => expect(etape()).toMatchObject({ i: ici - 1, couche: 0 }))
    expect(location.hash).toBe(p)
  })
})
