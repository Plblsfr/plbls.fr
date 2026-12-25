import { describe, expect, it } from 'vitest'
import { ajouter, apresEcriture, enAttente, fusionner, reorienter, type Operation } from './file'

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

  it('réunit ligne par ligne deux versions d’une même liste', () => {
    const de = (content: string, title = 'Courses') => ({ title, folder_id: null, content })
    const base = de('- [ ] Pain\n- [ ] Lait\n- [ ] Œufs')
    expect(fusionner(base, de('- [ ] Pain\n- [x] Lait\n- [ ] Œufs'), de('- [x] Pain\n- [ ] Lait\n- [ ] Œufs\n- [ ] Couches'))).toEqual(de('- [x] Pain\n- [x] Lait\n- [ ] Œufs\n- [ ] Couches'))
    expect(fusionner(base, de('- [ ] Pain\n- [ ] Lait\n- [ ] Œufs\n- [ ] Sel'), de('- [ ] Lait\n- [ ] Œufs', 'Marché'))).toEqual(de('- [ ] Lait\n- [ ] Œufs\n- [ ] Sel', 'Marché'))
    expect(fusionner(base, de('- [ ] Pain\n- [ ] Lait entier\n- [ ] Œufs'), de('- [ ] Pain\n- [x] Lait\n- [ ] Œufs'))).toBeNull()
    expect(fusionner(base, de(base.content, 'A'), de(base.content, 'B'))).toBeNull()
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
