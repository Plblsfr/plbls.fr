import { describe, expect, it } from 'vitest'
import { ajouter, apresEcriture, enAttente, reorienter, type Operation } from './file'

const creer: Operation = { op: 'creer-note', id: 'n', folder_id: null, title: 'a', content: '' }
const ecrire = (content: string, version = 1): Operation => ({ op: 'ecrire-note', id: 'n', folder_id: null, title: 'a', content, version })

describe('file d’envoi', () => {
  it('fond les écritures dans la création ou l’écriture en attente', () => {
    expect(ajouter([creer], ecrire('x'))).toEqual([{ ...creer, content: 'x' }])
    expect(ajouter([ecrire('x')], ecrire('y', 7))).toEqual([ecrire('y')])
  })

  it('ne touche jamais l’opération en cours d’envoi', () => {
    expect(ajouter([creer], ecrire('x'), true)).toEqual([creer, ecrire('x')])
    expect(ajouter([creer, ecrire('x')], ecrire('y'), true)).toEqual([creer, ecrire('y')])
  })

  it('une écriture après une suppression reste à part', () => {
    const f = ajouter([ecrire('x'), { op: 'supprimer-note', id: 'n' }], ecrire('y'))
    expect(f).toHaveLength(3)
  })

  it('supprimer une note jamais envoyée retire tout ce qui la concerne', () => {
    const joindre: Operation = { op: 'joindre', id: 'n', local: 'l', nom: 'a.png', type: 'image/png' }
    expect(ajouter([creer, joindre, ecrire('x', 0)], { op: 'supprimer-note', id: 'n' })).toEqual([joindre])
    expect(ajouter([creer], { op: 'supprimer-note', id: 'n' }, true)).toHaveLength(2)
  })

  it('fond les modifications de dossier', () => {
    const d: Operation = { op: 'creer-dossier', id: 'd', parent_id: null, name: 'A' }
    expect(ajouter([d], { op: 'modifier-dossier', id: 'd', name: 'B' })).toEqual([{ ...d, name: 'B' }])
    expect(ajouter([{ op: 'modifier-dossier', id: 'd', name: 'B' }], { op: 'modifier-dossier', id: 'd', parent_id: 'p' })).toEqual([{ op: 'modifier-dossier', id: 'd', name: 'B', parent_id: 'p' }])
  })

  it('reporte la nouvelle version et réoriente vers une copie de conflit', () => {
    expect(apresEcriture([ecrire('x', 1)], 'n', 2)).toEqual([ecrire('x', 2)])
    expect(reorienter([ecrire('x', 1)], 'n', 'c', 1)).toEqual([{ ...ecrire('x', 1), id: 'c' }])
    expect(enAttente([ecrire('x')], 'n')).toBe(true)
    expect(enAttente([{ op: 'supprimer-note', id: 'n' }], 'n')).toBe(false)
  })
})
