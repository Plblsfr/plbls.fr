import { describe, expect, it } from 'vitest'
import { type Cadre, couvreEcran, type FenetrePleinEcran, pleinEcranFenetre } from './plein-ecran'

const ECRAN: Cadre = { x: 0, y: 0, largeur: 1920, hauteur: 1080 }
const TRAVAIL: Cadre = { x: -8, y: -8, largeur: 1936, hauteur: 1048 }
const RESTAUREE: Cadre = { x: 200, y: 100, largeur: 1100, hauteur: 720 }

function fenetre(maximisee: boolean, options: { latence?: number; rates?: number } = {}) {
  const appels: string[] = []
  let plein = false
  let restant = 0
  let rates = options.rates ?? 0
  let cadre: Cadre = maximisee ? TRAVAIL : RESTAUREE
  let avantPlein: Cadre | null = null
  const f: FenetrePleinEcran = {
    isMaximized: async () => {
      if (restant > 0 && --restant === 0) { maximisee = false; if (!plein) cadre = RESTAUREE }
      return maximisee
    },
    isFullscreen: async () => plein,
    maximize: async () => { appels.push('maximize'); maximisee = true; cadre = TRAVAIL },
    unmaximize: async () => {
      appels.push('unmaximize')
      restant = options.latence ?? 0
      if (!restant) { maximisee = false; cadre = RESTAUREE }
    },
    setShadow: async (a) => { appels.push(`setShadow(${a})`) },
    setFullscreen: async (a) => {
      appels.push(`setFullscreen(${a})`)
      if (a === plein) return
      plein = a
      if (a) {
        avantPlein = cadre
        if (maximisee) appels.push('plein écran maximisé')
        else if (rates > 0) rates--
        else cadre = ECRAN
      } else if (avantPlein) {
        cadre = avantPlein
      }
    },
    cadre: async () => cadre,
    ecran: async () => ECRAN,
  }
  return { f, appels, etat: () => ({ plein, maximisee, cadre }) }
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
    const { f, appels, etat } = fenetre(true, { latence: 5 })
    const basculer = pleinEcranFenetre()
    await basculer(f, true)
    expect(appels).not.toContain('plein écran maximisé')
    expect(etat()).toEqual({ plein: true, maximisee: false, cadre: ECRAN })
  })

  it('laisse une fenêtre non maximisée dans sa taille à la sortie', async () => {
    const { f, appels, etat } = fenetre(false)
    const basculer = pleinEcranFenetre()
    await basculer(f, true)
    await basculer(f, false)
    expect(appels).toEqual(['setShadow(false)', 'setFullscreen(true)', 'setFullscreen(false)', 'setShadow(true)'])
    expect(etat().cadre).toEqual(RESTAUREE)
  })

  it('remaximise à la sortie même si le plein écran est redemandé pendant qu\'il est actif', async () => {
    const { f, appels, etat } = fenetre(true)
    const basculer = pleinEcranFenetre()
    await basculer(f, true)
    expect(basculer.actif()).toBe(true)
    await basculer(f, true)
    await basculer(f, false)
    expect(appels.at(-1)).toBe('maximize')
    expect(etat()).toEqual({ plein: false, maximisee: true, cadre: TRAVAIL })
    expect(basculer.actif()).toBe(false)
  })

  it('recommence quand la fenêtre ne couvre pas l\'écran après le passage en plein écran', async () => {
    const { f, appels, etat } = fenetre(true, { rates: 1 })
    const basculer = pleinEcranFenetre()
    await basculer(f, true)
    expect(appels.filter((a) => a === 'setFullscreen(true)')).toHaveLength(2)
    expect(etat()).toEqual({ plein: true, maximisee: false, cadre: ECRAN })
    await basculer(f, false)
    expect(etat()).toEqual({ plein: false, maximisee: true, cadre: TRAVAIL })
  })

  it('reste en plein écran après le dernier essai même si l\'écran n\'est pas couvert', async () => {
    const { f, etat } = fenetre(false, { rates: 10 })
    const basculer = pleinEcranFenetre()
    await basculer(f, true)
    expect(etat().plein).toBe(true)
  }, 15000)

  it('ne prend pas une fenêtre maximisée pour un plein écran, malgré ses bords hors de l\'écran', () => {
    expect(couvreEcran(TRAVAIL, ECRAN)).toBe(false)
    expect(couvreEcran(ECRAN, ECRAN)).toBe(true)
    expect(couvreEcran({ x: -8, y: -8, largeur: 1936, hauteur: 1096 }, ECRAN)).toBe(true)
    expect(couvreEcran(RESTAUREE, ECRAN)).toBe(false)
    expect(couvreEcran(null, ECRAN)).toBe(true)
  })
})
