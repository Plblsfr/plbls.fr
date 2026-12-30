import { describe, expect, it } from 'vitest'
import { ID_VOYAGE } from './essais'
import { lienPublic } from '../../socle/lib/config'
import '../../plbls/src/services'
import { lienPartage as lireLien, sansLienPartage } from '../../socle/lib/partage'
import { contenuPartage, lienPartage } from './lien'

const lienVoyage = (texte: string) => lireLien(texte)?.id ?? null

describe('lien de partage', () => {
  it('reconnaît un lien de voyage dans un message, quel que soit l’hôte', () => {
    expect(lienVoyage(`Regarde https://estompe.plbls.fr/#/voyages/partage/${ID_VOYAGE.toUpperCase()} !`)).toBe(ID_VOYAGE)
    expect(lienVoyage(`#/voyages/partage/${ID_VOYAGE}0`)).toBeNull()
    expect(lienVoyage(`#/voyages/v/${ID_VOYAGE}`)).toBeNull()
    expect(lienVoyage('rien ici')).toBeNull()
  })

  it('écrit le contenu envoyé : message, résumé, lien', () => {
    const texte = contenuPartage({ id: ID_VOYAGE, titre: 'Lyon → Biarritz', jours: 2, distance_m: 812000 }, '  On part samedi ? ')
    expect(texte.split('\n')).toEqual(['On part samedi ?', '🚗 Lyon → Biarritz · 2 jours · 812 km', lienPartage(ID_VOYAGE)])
    expect(lienVoyage(texte)).toBe(ID_VOYAGE)
    expect(contenuPartage({ id: ID_VOYAGE, titre: 'Aller', jours: 1, distance_m: 5000 }).split('\n')[0]).toBe('🚗 Aller · 1 jour · 5 km')
  })

  it('pointe vers le front web public depuis une app native', () => {
    expect(lienPublic('#/voyages/partage/x', 'https://estompe.plbls.fr')).toBe('https://estompe.plbls.fr/#/voyages/partage/x')
    expect(lienPublic('#/join/abc', '')).toBe(`${location.origin}${location.pathname}#/join/abc`)
  })

  it('retire le lien du texte affiché sous la card', () => {
    const texte = `On part ?\n🚗 Ski · 2 jours · 1 158 km\nhttps://tauri.localhost/#/voyages/partage/${ID_VOYAGE}`
    expect(sansLienPartage(texte)).toBe('On part ?\n🚗 Ski · 2 jours · 1 158 km')
    expect(sansLienPartage(`Avant https://estompe.plbls.fr/#/voyages/partage/${ID_VOYAGE} après`)).toBe('Avant  après')
  })
})
