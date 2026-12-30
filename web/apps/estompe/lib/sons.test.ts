import { afterEach, describe, expect, it } from 'vitest'
import { prefs } from '../../../socle/lib/prefs.svelte'
import { choixSon, doitJouer, notesDuSon, suivreNePasDeranger } from './sons'
import { EVENEMENTS_SONS, lireSons, lireSonsPerso, migrerAnciensSons, SONS_DEFAUT } from '../../../socle/lib/sons-catalogue'

const remettre = () => {
  prefs.voiceSounds = true
  prefs.sons = {}
  prefs.sonsPerso = {}
  prefs.sonsMiensSeuls = false
  prefs.sonsNePasDeranger = false
  suivreNePasDeranger(() => false)
}

describe('sons du vocal', () => {
  afterEach(remettre)

  it('joue Feutré par défaut, sauf le push-to-talk', () => {
    remettre()
    for (const { id } of EVENEMENTS_SONS) expect(choixSon(id)).toBe(id.startsWith('ptt') ? 'aucun' : 'feutre')
    expect(doitJouer('micCoupe')).toBe(true)
    expect(doitJouer('pttAppui')).toBe(false)
  })

  it('descend quand on coupe et monte quand on réactive', () => {
    for (const famille of ['feutre', 'classique'] as const) {
      for (const [coupe, active] of [['micCoupe', 'micActive'], ['casqueCoupe', 'casqueActive'], ['depart', 'arrivee'], ['autrePart', 'autreArrive']] as const) {
        const c = notesDuSon(coupe, famille).map((n) => n.frequence)
        const a = notesDuSon(active, famille).map((n) => n.frequence)
        expect(c.at(-1)!, `${famille} ${coupe}`).toBeLessThan(c[0])
        expect(a.at(-1)!, `${famille} ${active}`).toBeGreaterThan(a[0])
      }
    }
  })

  it('distingue le casque du micro par un registre plus grave', () => {
    const grave = (s: 'micCoupe' | 'casqueCoupe') => Math.min(...notesDuSon(s, 'feutre').map((n) => n.frequence))
    expect(grave('casqueCoupe')).toBeLessThan(grave('micCoupe'))
  })

  it('Feutré est plus grave et plus lent que Classique', () => {
    const f = notesDuSon('arrivee', 'feutre')
    const c = notesDuSon('arrivee', 'classique')
    expect(f[0].frequence).toBeLessThan(c[0].frequence)
    expect(f.at(-1)!.debut).toBeGreaterThan(c.at(-1)!.debut)
  })

  it('respecte l\'interrupteur général, sauf pour les messages', () => {
    prefs.voiceSounds = false
    expect(doitJouer('micCoupe')).toBe(false)
    expect(doitJouer('message')).toBe(true)
  })

  it('ne joue rien pour un évènement réglé sur « Aucun »', () => {
    prefs.sons = { micCoupe: 'aucun' }
    expect(doitJouer('micCoupe')).toBe(false)
    expect(doitJouer('micActive')).toBe(true)
  })

  it('revient au son par défaut quand le fichier personnel manque', () => {
    prefs.sons = { arrivee: 'perso', pttAppui: 'perso' }
    expect(choixSon('arrivee')).toBe('feutre')
    expect(choixSon('pttAppui')).toBe('aucun')
    prefs.sonsPerso = { arrivee: 'data:audio/ogg;base64,AA' }
    expect(choixSon('arrivee')).toBe('perso')
  })

  it('tait les sons des autres casque coupé ou avec « Seulement mes actions »', () => {
    expect(doitJouer('autreArrive', { casque: true })).toBe(false)
    expect(doitJouer('casqueActive', { casque: true })).toBe(true)
    prefs.sonsMiensSeuls = true
    for (const s of ['autreArrive', 'autrePart', 'partage'] as const) expect(doitJouer(s)).toBe(false)
    expect(doitJouer('micCoupe')).toBe(true)
    expect(doitJouer('connexionPerdue')).toBe(true)
  })

  it('se tait en « ne pas déranger » seulement si l\'option est cochée', () => {
    suivreNePasDeranger(() => true)
    expect(doitJouer('micCoupe')).toBe(true)
    prefs.sonsNePasDeranger = true
    expect(doitJouer('micCoupe')).toBe(false)
    expect(doitJouer('message')).toBe(false)
  })
})

describe('réglages enregistrés des sons', () => {
  it('reprend les anciens sons d\'arrivée et de départ coupés ou personnels', () => {
    expect(migrerAnciensSons({ joinSound: 'off', leaveSound: 'custom', customLeave: 'data:audio/wav;base64,AA' })).toEqual({
      sons: { arrivee: 'aucun', autreArrive: 'aucun', depart: 'perso', autrePart: 'perso' },
      sonsPerso: { depart: 'data:audio/wav;base64,AA', autrePart: 'data:audio/wav;base64,AA' },
    })
  })

  it('passe les anciens bips choisis à Feutré', () => {
    expect(migrerAnciensSons({ joinSound: 'chime', leaveSound: 'custom', customLeave: '' })).toEqual({ sons: {}, sonsPerso: {} })
  })

  it('ignore les valeurs inconnues', () => {
    expect(lireSons({ micCoupe: 'classique', inconnu: 'feutre', depart: 'fort' })).toEqual({ micCoupe: 'classique' })
    expect(lireSons('feutre')).toEqual({})
    expect(lireSonsPerso({ arrivee: 'data:audio/ogg;base64,AA', depart: 'https://exemple.fr/son.ogg', x: 'data:audio/ogg;base64,AA' })).toEqual({ arrivee: 'data:audio/ogg;base64,AA' })
  })

  it('couvre chaque évènement par un son par défaut', () => {
    expect(Object.keys(SONS_DEFAUT).sort()).toEqual(EVENEMENTS_SONS.map((e) => e.id).sort())
  })
})
