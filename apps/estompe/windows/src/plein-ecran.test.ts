import { describe, expect, it } from 'vitest'
import { type FenetrePleinEcran, pleinEcranFenetre } from './plein-ecran'

function fenetre(maximisee: boolean) {
  const appels: string[] = []
  const f: FenetrePleinEcran = {
    isMaximized: async () => maximisee,
    maximize: async () => { appels.push('maximize'); maximisee = true },
    unmaximize: async () => { appels.push('unmaximize'); maximisee = false },
    setShadow: async (a) => { appels.push(`setShadow(${a})`) },
    setFullscreen: async (a) => { appels.push(`setFullscreen(${a})`); if (a && maximisee) appels.push('plein écran maximisé') },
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

  it('laisse une fenêtre non maximisée dans sa taille à la sortie', async () => {
    const { f, appels } = fenetre(false)
    const basculer = pleinEcranFenetre()
    await basculer(f, true)
    await basculer(f, false)
    expect(appels).toEqual(['setShadow(false)', 'setFullscreen(true)', 'setFullscreen(false)', 'setShadow(true)'])
  })
})
