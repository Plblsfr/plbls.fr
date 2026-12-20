import { describe, expect, it } from 'vitest'
import { ETAT_VIDE, basculer, choisis, parseDossiers, parseEtat } from './pellicule'

describe('sauvegarde des photos (pont Android)', () => {
  it('lit l’état du pont et retombe sur les défauts', () => {
    const e = parseEtat('{"disponible":true,"actif":true,"wifi":false,"dossiers":null,"acces":"partiel","restants":12,"fichier":"IMG_1.jpg","erreur":"","aConfirmer":60}')
    expect(e).toMatchObject({ disponible: true, actif: true, wifi: false, dossiers: null, acces: 'partiel', restants: 12, fichier: 'IMG_1.jpg', aConfirmer: 60 })
    expect(parseEtat('pas du json')).toEqual(ETAT_VIDE)
    expect(parseEtat('{"acces":"tout","restants":"beaucoup","dossiers":["a",3]}')).toMatchObject({ acces: 'non', restants: 0, dossiers: ['a'] })
  })

  it('choisit l’appareil photo par défaut puis garde le choix de la personne', () => {
    const dossiers = parseDossiers('[{"id":"1","label":"Camera","nombre":900,"parDefaut":true},{"id":"2","label":"Screenshots","nombre":40},{"label":"x"}]')
    expect(dossiers.map((d) => d.id)).toEqual(['1', '2'])
    expect([...choisis(ETAT_VIDE, dossiers)]).toEqual(['1'])
    expect(basculer(ETAT_VIDE, dossiers, '2', true)).toEqual(['1', '2'])
    expect(basculer({ ...ETAT_VIDE, dossiers: ['1', '2'] }, dossiers, '1', false)).toEqual(['2'])
    expect(parseDossiers('{}')).toEqual([])
  })
})
