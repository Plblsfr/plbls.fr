import { describe, expect, it } from 'vitest'
import { deplacer, rayon, ranger, reprendre, survoler, zoneDe } from './plateau'

const ordre = [['a'], ['b', 'c'], ['d']]
const zone = zoneDe(1000, ordre, 0)
const noms = (g: { m: string[] }[]) => g.map((x) => [...x.m].sort())

describe('plateau de déploiement', () => {
  it('range les étapes dans l’ordre, sans qu’elles se touchent', () => {
    for (const W of [1000, 340]) {
      const z = zoneDe(W, ordre, 2)
      const g = ranger(ordre, z)
      expect(noms(g)).toEqual(ordre)
      const axe = z.vert ? 'y' : 'x'
      expect(g[0][axe]).toBeLessThan(g[1][axe])
      expect(g[1][axe]).toBeLessThan(g[2][axe])
      g.forEach((p, i) => g.slice(i + 1).forEach((q) => expect(Math.hypot(p.x - q.x, p.y - q.y)).toBeGreaterThan((rayon(p.m.length, z.vert) + rayon(q.m.length, z.vert)) * 0.8)))
    }
  })
  it('centre une grande étape sur un téléphone', () => {
    const grande = [Array.from({ length: 15 }, (_, i) => `s${i}`)]
    expect(ranger(grande, zoneDe(358, grande, 0))[0].x).toBe(179)
  })
  it('rapprocher met dans la même étape, éloigner crée une étape', () => {
    const g = ranger(ordre, zone)
    const pres = survoler(g, { noms: ['a'], x: g[2].x + 60, y: g[2].y }, zone)
    expect(noms(pres.groupes)).toEqual([['b', 'c'], ['a', 'd']])
    expect(pres.vise?.m).toContain('a')
    const loin = survoler(g, { noms: ['b'], x: 20, y: 400 }, zone)
    expect(noms(loin.groupes)).toEqual([['b'], ['a'], ['c'], ['d']])
  })
  it('déposer dans le tiroir retire le service', () => {
    const v = survoler(ranger(ordre, zone), { noms: ['d'], x: 500, y: zone.H + 20 }, zone)
    expect(v.hors).toBe(true)
    expect(noms(v.groupes)).toEqual([['a'], ['b', 'c']])
  })
  it('déplace au clavier', () => {
    expect(deplacer(ordre, 'a', 2)).toEqual([['b', 'c'], ['d', 'a']])
    expect(deplacer(ordre, 'b', 2, true)).toEqual([['a'], ['c'], ['b'], ['d']])
    expect(deplacer(ordre, 'd', 'hors')).toEqual([['a'], ['b', 'c']])
    expect(deplacer(ordre, 'b', 1)).toBe(ordre)
  })
  it('reprend le dernier ordre sans les services disparus', () => {
    expect(reprendre([['a', 'x'], ['x'], ['b']], ['a', 'b', 'c'])).toEqual([['a'], ['b']])
    expect(reprendre(null, ['a'])).toEqual([])
  })
})
