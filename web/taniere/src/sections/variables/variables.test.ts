import { describe, expect, it } from 'vitest'
import { adresse, aRemplir, changements, correspond, type Donnees, doublons, enRetard, entrees, faitPerdre, garderSeparees, generer, type Modifs, partager, prefixe, renouvelable, TIRAGE, type Variable } from './variables'

const place = (service: string, p = {}) => ({ service, in_coolify: true, deployed: true, filled: true, locked: false, value: null, ...p })
const variable = (name: string, services: string[], v: Partial<Variable> = {}): Variable => ({ name, role: 'Rôle', known: true, secret: false, optional: false, external: false, loss: null, note: null, advised_days: null, filled: true, differs: false, locked: false, vault: false, in_coolify: true, changed_at: null, value: null, same: null, places: services.map((s) => place(s, { filled: v.filled ?? true })), ...v })
const donnees = (variables: Variable[], d: Partial<Donnees> = {}): Donnees => ({ stored: 0, age: 0, services: [], variables, pending: [], rotations: {}, groups: [], sites: [], ...d })
const une = (v: Variable, m: Modifs = {}, d: Partial<Donnees> = {}) => entrees(donnees([v], d), m)[0]
const JOUR = 86_400_000

describe('changements envoyés', () => {
  const v = variable('A_TOKEN', ['aegis', 'vigie'], { secret: true })
  it('une nouvelle valeur part dans tous les services', () => {
    expect(changements(une(v, { A_TOKEN: { valeur: 'x' } }))).toEqual([{ name: 'A_TOKEN', value: 'x', to: ['aegis', 'vigie'], remove: [] }])
    expect(changements(une(v))).toEqual([])
  })
  it('donner ou retirer ne touche que le service concerné, sans envoyer la valeur', () => {
    const e = une(v, { A_TOKEN: { services: ['aegis', 'web'] } })
    expect(changements(e)).toEqual([{ name: 'A_TOKEN', to: ['web'], remove: ['vigie'] }])
    expect(e.touches).toEqual(['vigie', 'web'])
  })
  it('un service absent de Coolify est ignoré', () => {
    const w = { ...v, places: [place('aegis'), place('vigie', { deployed: false, in_coolify: false })] }
    expect(changements(une(w, { A_TOKEN: { valeur: 'x' } }))[0].to).toEqual(['aegis'])
  })
  it('un champ vidé n’efface qu’une variable facultative', () => {
    expect(changements(une(v, { A_TOKEN: { valeur: '' } }))).toEqual([])
    expect(changements(une({ ...v, optional: true }, { A_TOKEN: { valeur: '' } }))[0].value).toBe('')
  })
  it('dans un groupe, chaque service garde son nom', () => {
    const d = donnees([variable('E_CLE', ['entracte'], { same: 1 }), variable('R_CLE', ['regie'], { same: 1 })], { groups: [{ names: ['E_CLE', 'R_CLE'], shared: true, name: 'E_CLE' }] })
    const [e] = entrees(d, { E_CLE: { valeur: 'x' } })
    expect(changements(e).map((c) => [c.name, ...c.to])).toEqual([['E_CLE', 'entracte'], ['R_CLE', 'regie']])
  })
  it('une variable ajoutée devient une entrée', () => {
    const e = entrees(donnees([]), { NEUVE: { valeur: 'x', services: ['web'] } })
    expect(changements(e[0])).toEqual([{ name: 'NEUVE', value: 'x', to: ['web'], remove: [] }])
  })
})

describe('doublons', () => {
  const vars = [variable('ENTRACTE_RADARR_URL', ['entracte'], { same: 1, value: 'http://r' }), variable('REGIE_RADARR_URL', ['regie'], { same: 1, value: 'http://r' })]
  it('se proposent, se partagent sous le nom commun et se refusent', () => {
    const l = entrees(donnees(vars), {})
    expect(doublons(l, [])).toHaveLength(1)
    const groupes = partager([], l, new Set(vars.map((v) => v.name)))
    expect(groupes[0].name).toBe('RADARR_URL')
    expect(entrees(donnees(vars, { groups: groupes }), {}).map((e) => [e.nom, e.services.length])).toEqual([['RADARR_URL', 2]])
    const refuses = garderSeparees(groupes, groupes[0].names)
    expect(refuses).toHaveLength(1)
    expect(doublons(l, refuses)).toEqual([])
  })
  it('une valeur en cours de changement ne compte plus', () => {
    expect(doublons(entrees(donnees(vars), { REGIE_RADARR_URL: { valeur: 'autre' } }), [])).toEqual([])
  })
})

describe('rotation et perte', () => {
  const vieux = variable('A_TOKEN', ['aegis'], { secret: true, advised_days: 90, changed_at: new Date(0).toISOString() })
  it('un secret est en retard à la date conseillée, ou à celle choisie', () => {
    expect(enRetard(une(vieux), {}, 89 * JOUR)).toBe(false)
    expect(enRetard(une(vieux), {}, 90 * JOUR)).toBe(true)
    expect(enRetard(une(vieux), { A_TOKEN: 0 }, 900 * JOUR)).toBe(false)
    expect(enRetard(une(vieux, { A_TOKEN: { valeur: 'x' } }), {}, 900 * JOUR)).toBe(false)
  })
  it('monter une durée ne perd rien, la baisser ou changer une clé si', () => {
    const jours = variable('J', ['vigie'], { loss: 'Tout', value: '30' })
    expect(['30', '60', '7'].map((valeur) => faitPerdre(une(jours, { J: { valeur } })))).toEqual([false, false, true])
    const cle = variable('C', ['tirelire'], { loss: 'Tout', secret: true })
    expect(faitPerdre(une(cle, { C: { valeur: 'x' } }))).toBe(true)
    expect(faitPerdre(une(variable('C', ['tirelire'], { loss: 'Tout', secret: true, filled: false }), { C: { valeur: 'x' } }))).toBe(false)
  })
  it('pas de renouvellement d’un geste pour une clé externe, à perte, d’un site ou du coffre', () => {
    const libre = variable('A', ['aegis'], { secret: true })
    expect(renouvelable(une(libre), [])).toBe(true)
    for (const v of [{ external: true }, { loss: 'x' }, { vault: true }]) expect(renouvelable(une({ ...libre, ...v }), [])).toBe(false)
    expect(renouvelable(une(libre), [{ name: 'S', url: 'https://exemple.fr', keys: ['A'] }])).toBe(false)
  })
})

it('à remplir, recherche, préfixe et adresses', () => {
  expect(aRemplir(une(variable('A', ['web'], { filled: false })))).toBe(true)
  expect(aRemplir(une(variable('A', ['web'], { filled: false, optional: true })))).toBe(false)
  expect(correspond(une(variable('A_TOKEN', ['web'], { secret: true })), ['secret', 'web'])).toBe(true)
  expect([prefixe('vigie', []), prefixe('web', ['GEOPF_URL', 'FUSEAU'])]).toEqual(['VIGIE_', ''])
  expect(adresse('exemple.fr/cles')?.href).toBe('https://exemple.fr/cles')
  expect([adresse('javascript:alert(1)'), adresse('http://exemple.fr'), adresse('')]).toEqual([null, null, null])
})

it('générateur', () => {
  expect(generer(TIRAGE)).toMatch(/^[A-Za-z0-9]{48}$/)
  expect(generer({ ...TIRAGE, longueur: 128, lisible: true })).toMatch(/^[A-HJ-NP-Za-kmnopqrstuvwxyz2-9]{128}$/)
  expect(generer({ ...TIRAGE, genre: 'hex' })).toMatch(/^[0-9a-f]{48}$/)
  expect(atob(generer({ ...TIRAGE, genre: 'b64', longueur: 32 }))).toHaveLength(32)
  expect(generer({ ...TIRAGE, genre: 'uuid' })).toMatch(/^[0-9a-f-]{36}$/)
})
