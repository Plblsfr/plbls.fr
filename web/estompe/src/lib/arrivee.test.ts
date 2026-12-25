import { describe, expect, it } from 'vitest'
import { codeInvitation, phraseInvitation, pseudoDuCompte } from './arrivee'

describe('arrivée par une invitation', () => {
  it('lit un lien complet, un code seul ou une saisie en minuscules', () => {
    expect(codeInvitation(' https://plbls.fr/#/join/abcde-23456 ')).toBe('ABCDE-23456')
    expect(codeInvitation('abcde-23456')).toBe('ABCDE-23456')
    expect(codeInvitation('autre')).toBe('AUTRE')
  })
  it('compte les membres et nomme la personne qui invite', () => {
    const l = { name: 'La Bande', icon_version: 0, members: 12, invited_by: 'Camille' }
    expect(phraseInvitation(l)).toBe('12 membres, invité par Camille')
    expect(phraseInvitation({ ...l, members: 1 })).toBe('1 membre, invité par Camille')
  })
  it('propose le premier mot du compte, sans accent ni adresse', () => {
    expect(pseudoDuCompte({ account_name: 'Théo Marchand' })).toBe('Theo')
    expect(pseudoDuCompte({ account_name: 'lea.durand@plbls.fr' })).toBe('lea.durand')
    expect(pseudoDuCompte({ account_name: 'Jo' })).toBe('')
    expect(pseudoDuCompte({})).toBe('')
  })
})
