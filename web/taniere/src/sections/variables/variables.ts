export interface Place { service: string; in_coolify: boolean; deployed: boolean; filled: boolean; locked: boolean; value: string | null }
export interface Variable {
  name: string; role: string | null; known: boolean; secret: boolean; optional: boolean; external: boolean; loss: string | null; note: string | null; advised_days: number | null
  filled: boolean; differs: boolean; locked: boolean; vault: boolean; in_coolify: boolean; changed_at: string | null; value: string | null; same: number | null; places: Place[]
}
export interface Groupe { names: string[]; shared: boolean; name: string }
export interface Site { name: string; url: string; keys: string[] }
export interface Donnees {
  stored: number
  age: number
  services: { name: string; deployed: boolean }[]
  variables: Variable[]
  pending: string[]
  rotations: Record<string, number>
  groups: Groupe[]
  sites: Site[]
}
export interface Modif { valeur?: string; services?: string[] }
export type Modifs = Record<string, Modif>
export interface Entree {
  nom: string; vars: Variable[]; places: Place[]; origine: string[]; services: string[]; secret: boolean; valeur: string | null; remplie: boolean; differe: boolean
  externe: boolean; perte: string | null; note: string | null; modif: Modif; touches: string[]; groupe: Groupe | null
}
export interface Changement { name: string; value?: string; to: string[]; remove: string[] }

const CACHE = /(TOKEN|SECRET|PASSWORD|MOT_DE_PASSE|_KEY|_CLE)$/
export const semblerSecret = (nom: string) => CACHE.test(nom) && !/PUBLIC_KEY$/.test(nom)
export const nomPropre = (t: string) => t.trim().toUpperCase().replace(/[^A-Z0-9_]/g, '_')
export const cleGroupe = (noms: string[]) => [...noms].sort().join(' ')
const dedans = (noms: string[], dans: string[]) => noms.every((n) => dans.includes(n))
const uniques = (l: string[]) => [...new Set(l)]

export function changements(e: Pick<Entree, 'vars' | 'modif' | 'places'>): Changement[] {
  const { services } = e.modif
  const valeur = e.modif.valeur === '' && e.vars.some((v) => !v.optional) ? undefined : e.modif.valeur
  const pose = new Set(e.places.map((p) => p.service))
  const ajoutes = (services ?? []).filter((s) => !pose.has(s))
  return e.vars.flatMap((v, i) => {
    const garde = (p: Place) => !services || services.includes(p.service)
    const to = [...(valeur === undefined ? [] : v.places.filter((p) => p.deployed && garde(p)).map((p) => p.service)), ...(i ? [] : ajoutes)]
    const remove = v.places.filter((p) => p.in_coolify && !garde(p)).map((p) => p.service)
    return to.length || remove.length ? [{ name: v.name, ...(valeur === undefined ? {} : { value: valeur }), to, remove }] : []
  })
}

const manque = (v: Variable) => !v.optional && v.places.some((p) => p.deployed && !p.filled)

function entree(vars: Variable[], modifs: Modifs, groupe: Groupe | null): Entree {
  const nom = groupe?.name || vars[0].name
  const places = vars.flatMap((v) => v.places)
  const origine = uniques(places.map((p) => p.service)).sort()
  const modif = modifs[nom] ?? {}
  const egales = vars.every((v) => !v.differs && !v.locked && v.same === vars[0].same && v.value === vars[0].value)
  const e = {
    nom, vars, places, origine, modif, groupe,
    services: modif.services ?? origine,
    secret: vars.some((v) => v.secret),
    valeur: modif.valeur ?? (egales ? vars[0].value : null),
    remplie: modif.valeur !== undefined ? modif.valeur !== '' : !vars.some(manque) && places.some((p) => p.filled),
    differe: modif.valeur === undefined && (vars.length > 1 ? !egales : vars[0].differs),
    externe: vars.some((v) => v.external),
    perte: vars.find((v) => v.loss)?.loss ?? null,
    note: vars.find((v) => v.note)?.note ?? null,
  }
  return { ...e, touches: uniques(changements(e).flatMap((c) => [...c.to, ...c.remove])).sort() }
}

const nouvelle = (name: string): Variable => ({ name, role: null, known: false, secret: true, optional: true, external: false, loss: null, note: null, advised_days: null, filled: false, differs: false, locked: false, vault: false, in_coolify: false, changed_at: null, value: null, same: null, places: [] })

export function entrees(d: Donnees, modifs: Modifs): Entree[] {
  const parNom = new Map(d.variables.map((v) => [v.name, v]))
  const pris = new Set<string>()
  const liste: Entree[] = []
  for (const g of d.groups) {
    if (!g.shared || g.names.some((n) => !parNom.has(n) || pris.has(n))) continue
    for (const n of g.names) pris.add(n)
    liste.push(entree(g.names.map((n) => parNom.get(n)!), modifs, g))
  }
  for (const v of d.variables) if (!pris.has(v.name)) liste.push(entree([v], modifs, null))
  const connus = new Set(liste.map((e) => e.nom))
  for (const n of Object.keys(modifs)) if (!connus.has(n)) liste.push(entree([nouvelle(n)], modifs, null))
  return liste
}

export function doublons(liste: Entree[], groupes: Groupe[]): { cle: string; entrees: Entree[] }[] {
  const par = new Map<number, Entree[]>()
  for (const e of liste) {
    const { same } = e.vars[0]
    if (same === null || e.differe || e.modif.valeur !== undefined) continue
    par.set(same, [...(par.get(same) ?? []), e])
  }
  const refuses = groupes.filter((g) => !g.shared).map((g) => g.names)
  return [...par.values()]
    .filter((l) => l.length > 1 && !refuses.some((r) => dedans(l.flatMap((e) => e.vars.map((v) => v.name)), r)))
    .map((l) => ({ cle: cleGroupe(l.map((e) => e.nom)), entrees: l }))
    .sort((a, b) => Number(b.entrees.some((e) => e.secret)) - Number(a.entrees.some((e) => e.secret)) || a.entrees.length - b.entrees.length || a.cle.localeCompare(b.cle))
}

export function nomCommun(l: Entree[], pris: Set<string>): string {
  const partagee = l.filter((e) => e.origine.length > 1).sort((a, b) => b.origine.length - a.origine.length)[0]
  if (partagee) return partagee.nom
  const mots = l.map((e) => e.nom.split('_').reverse())
  let n = 0
  while (mots.every((m) => m.length > n + 1 && m[n] === mots[0][n])) n++
  const fin = mots[0].slice(0, n).reverse().join('_')
  return n > 1 && !pris.has(fin) ? fin : l[0].nom
}

export function partager(groupes: Groupe[], l: Entree[], pris: Set<string>): Groupe[] {
  const names = l.flatMap((e) => e.vars.map((v) => v.name))
  return [...groupes.filter((g) => !dedans(g.names, names)), { names, shared: true, name: nomCommun(l, pris) }]
}
export const garderSeparees = (groupes: Groupe[], names: string[]): Groupe[] => [...groupes.filter((g) => !dedans(g.names, names)), { names, shared: false, name: '' }]

export const DUREES: [number, string][] = [[30, '30 jours'], [90, '90 jours'], [180, '180 jours'], [365, '1 an'], [0, 'Jamais']]
export const duree = (e: Entree, rotations: Record<string, number>) => rotations[e.vars[0].name] ?? e.vars[0].advised_days ?? 0
export function age(e: Entree, maintenant: number): number | null {
  if (e.modif.valeur !== undefined) return 0
  const dates = e.vars.flatMap((v) => (v.changed_at ? [Date.parse(v.changed_at)] : []))
  return dates.length ? Math.max(0, Math.floor((maintenant - Math.min(...dates)) / 86_400_000)) : null
}
export function enRetard(e: Entree, rotations: Record<string, number>, maintenant: number): boolean {
  const jours = duree(e, rotations)
  return e.secret && !e.perte && e.remplie && jours > 0 && (age(e, maintenant) ?? 0) >= jours
}

export const aRemplir = (e: Entree) => !e.modif.valeur && e.vars.some(manque)
export const duCoffre = (e: Entree) => e.modif.valeur === undefined && e.vars.some((v) => v.vault)
export const renouvelable = (e: Entree, sites: Site[]) => e.secret && e.remplie && !e.perte && !e.externe && !e.vars.some((v) => v.vault) && !siteDe(e, sites) && e.places.some((p) => p.deployed)
export const siteDe = (e: Entree, sites: Site[]) => sites.find((s) => e.vars.some((v) => s.keys.includes(v.name)))

const NOMBRE = /^\d+$/
export function faitPerdre(e: Entree): boolean {
  const { valeur } = e.modif
  if (!e.perte || valeur === undefined || !e.places.some((p) => p.filled) || !e.touches.length) return false
  const avant = e.vars[0].value
  return !(avant !== null && (avant === valeur || (NOMBRE.test(avant) && NOMBRE.test(valeur) && Number(valeur) >= Number(avant))))
}

export function prefixe(service: string, noms: string[]): string {
  const p = `${service.toUpperCase().replace(/[^A-Z0-9]/g, '_')}_`
  return !noms.length || noms.filter((n) => n.startsWith(p)).length * 2 >= noms.length ? p : ''
}

export function correspond(e: Entree, mots: string[], service = ''): boolean {
  const texte = [e.nom, ...e.vars.flatMap((v) => [v.name, v.role ?? '']), e.secret ? 'secret' : e.valeur || 'vide', service || e.services.join(' ')].join(' ').toLowerCase()
  return mots.every((m) => texte.includes(m))
}

export function adresse(brut: string): URL | null {
  const t = brut.trim()
  try {
    const u = new URL(/^[a-z][a-z0-9+.-]*:/i.test(t) ? t : `https://${t}`)
    return t && u.protocol === 'https:' && !u.username && u.hostname.includes('.') ? u : null
  } catch { return null }
}

export type Tirage = { genre: 'alnum' | 'hex' | 'b64' | 'uuid'; longueur: number; symboles: boolean; lisible: boolean }
export const TIRAGE: Tirage = { genre: 'alnum', longueur: 48, symboles: false, lisible: false }
export const GENRES: { valeur: Tirage['genre']; label: string }[] = [{ valeur: 'alnum', label: 'Lettres et chiffres' }, { valeur: 'hex', label: 'Hexadécimal' }, { valeur: 'b64', label: 'Base64' }, { valeur: 'uuid', label: 'UUID' }]
const LETTRES = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789'

export function tirer(alphabet: string, n: number): string {
  const limite = 256 - (256 % alphabet.length)
  let s = ''
  while (s.length < n) for (const o of crypto.getRandomValues(new Uint8Array(n))) if (o < limite && s.length < n) s += alphabet[o % alphabet.length]
  return s
}

export function generer({ genre, longueur, symboles, lisible }: Tirage): string {
  if (genre === 'uuid') return crypto.randomUUID()
  if (genre === 'hex') return tirer('0123456789abcdef', longueur)
  if (genre === 'b64') return btoa(String.fromCharCode(...crypto.getRandomValues(new Uint8Array(longueur))))
  return tirer((lisible ? LETTRES.replace(/[0O1lI]/g, '') : LETTRES) + (symboles ? '-_.~!*' : ''), longueur)
}

export const nouveaux = (modifs: Modifs, partis: Modifs): Modifs => Object.fromEntries(Object.entries(modifs).filter(([n, m]) => partis[n] !== m))
export const lisible = (v: string) => v.replace(/(^|,)\w+:\/\//g, '$1').replace(/,/g, ', ').replace(/^true$/, 'oui').replace(/^false$/, 'non')
export const NOM = /^[A-Z][A-Z0-9_]{0,99}$/
