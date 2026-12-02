import { describe, expect, it } from 'vitest'
import { type FenetrePleinEcran, pleinEcranFenetre } from './plein-ecran'

function fenetre(maximisee: boolean, latence = 0) {
  const appels: string[] = []
  let plein = false
  let restant = 0
  const f: FenetrePleinEcran = {
    isMaximized: async () => {
      if (restant > 0 && --restant === 0) maximisee = false
      return maximisee
    },
    isFullscreen: async () => plein,
    maximize: async () => { appels.push('maximize'); maximisee = true },
    unmaximize: async () => { appels.push('unmaximize'); restant = latence; if (latence === 0) maximisee = false },
    setShadow: async (a) => { appels.push(`setShadow(${a})`) },
    setFullscreen: async (a) => {
      appels.push(`setFullscreen(${a})`)
      if (a && maximisee) appels.push('plein écran maximisé')
      else plein = a
    },
  }
  return { f, appels }
}

describe('plein écran de la fenêtre sans cadre', () => {
  it('ne passe jamais en plein écran une fenêtre maximisée, et la remaximise à la sortie', async () => {
    const { f, appels } = fenetre(true)
    const basculer = pleinEcranFenetre()
    await basculer(f, true)
    await basculer(f, false)
    expect(appels).not.toContain('plein écran maximisé')
    expect(appels).toEqual(['unmaximize', 'setShadow(false)', 'setFullscreen(true)', 'setFullscreen(false)', 'setShadow(true)', 'maximize'])
  })

  it('attend la fin de la dé-maximisation avant de passer en plein écran', async () => {
    const { f, appels } = fenetre(true, 5)
    const basculer = pleinEcranFenetre()
    await basculer(f, true)
    expect(appels).not.toContain('plein écran maximisé')
    expect(await f.isFullscreen()).toBe(true)
  })

  it('laisse une fenêtre non maximisée dans sa taille à la sortie', async () => {
    const { f, appels } = fenetre(false)
    const basculer = pleinEcranFenetre()
    await basculer(f, true)
    await basculer(f, false)
    expect(appels).toEqual(['setShadow(false)', 'setFullscreen(true)', 'setFullscreen(false)', 'setShadow(true)'])
  })
})
