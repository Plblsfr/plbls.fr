import { describe, expect, it, vi } from 'vitest'
import { RechercheVive } from './recherche.svelte'

const attendre = () => new Promise((r) => setTimeout(r))

function banc(min?: number) {
  const retours: Record<string, { ok(r: string[]): void; ko(e: Error): void }> = {}
  const source = vi.fn((q: string) => new Promise<string[]>((ok, ko) => { retours[q] = { ok, ko } }))
  return { retours, source, vive: new RechercheVive(source, min) }
}

describe('RechercheVive', () => {
  it('ignore une réponse en retard', async () => {
    const { retours, vive } = banc()
    void vive.lancer('ph')
    void vive.lancer('phare')
    retours.phare.ok(['Le Phare'])
    await attendre()
    retours.ph.ok(['Philadelphia'])
    await attendre()
    expect(vive.resultats).toEqual(['Le Phare'])
    expect(vive.enCours).toBe(false)
  })
  it('relance le même mot quand les données ont changé, sans vider la liste', async () => {
    const { retours, source, vive } = banc()
    void vive.lancer('phare')
    retours.phare.ok(['Le Phare'])
    await attendre()
    void vive.relancer('phare')
    expect(source).toHaveBeenCalledTimes(2)
    expect(vive.resultats).toEqual(['Le Phare'])
  })
  it('ouvre le premier résultat, même demandé avant la réponse, sans chercher deux fois', async () => {
    const { retours, source, vive } = banc()
    const ouvrir = vi.fn()
    void vive.lancer('phare')
    const p = vive.premier(' phare ', ouvrir)
    retours.phare.ok(['Le Phare', 'Autre'])
    await p
    expect(ouvrir).toHaveBeenCalledExactlyOnceWith('Le Phare')
    expect(source).toHaveBeenCalledTimes(1)
  })
  it('n’ouvre rien si la saisie a changé entre-temps', async () => {
    const { retours, vive } = banc()
    const ouvrir = vi.fn()
    const p = vive.premier('ph', ouvrir)
    void vive.lancer('pha')
    retours.ph.ok(['Philadelphia'])
    await p
    expect(ouvrir).not.toHaveBeenCalled()
  })
  it('garde l’erreur, puis permet de réessayer le même texte', async () => {
    const { retours, source, vive } = banc()
    void vive.lancer('phare')
    retours.phare.ko(new Error('coupé'))
    await attendre()
    expect(vive.erreur).toBeTruthy()
    void vive.lancer('phare')
    expect(vive.erreur).toBe('')
    expect(source).toHaveBeenCalledTimes(2)
  })
  it('se vide sous le minimum de lettres', async () => {
    const { retours, source, vive } = banc(2)
    void vive.lancer('ph')
    retours.ph.ok(['Le Phare'])
    await attendre()
    await vive.lancer('p')
    expect(vive.resultats).toBeNull()
    expect(source).toHaveBeenCalledTimes(1)
  })
})
