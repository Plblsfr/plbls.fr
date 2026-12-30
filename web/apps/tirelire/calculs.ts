import type { Abonnement, Categorie, CleCategorie, Operation, OperationQuestion, Periode, PointHistorique, Question, Resume } from './api'
import { ecartRond, euros, eurosRonds, iso, jourMois, leJour, lire, majuscule, moisCourt, moisLong, moisSeul } from './formats'

export const NOMS: Record<CleCategorie, string> = {
  logement: 'Logement', courses: 'Courses', restaurants: 'Restaurants', transport: 'Transport', sante: 'Santé', abonnements: 'Abonnements',
  loisirs: 'Loisirs', shopping: 'Shopping', impots_banque: 'Impôts et banque', divers: 'Divers', revenus: 'Revenus', epargne: 'Épargne',
}
export const CLES = Object.keys(NOMS) as CleCategorie[]
export const DEPENSES = CLES.filter((c) => c !== 'revenus' && c !== 'epargne')

export const estCle = (cle: string | undefined): cle is CleCategorie => !!cle && Object.hasOwn(NOMS, cle)
export const nomDe = (cle: CleCategorie | null, categories?: Categorie[] | null) => (cle ? (categories?.find((c) => c.key === cle)?.name ?? NOMS[cle] ?? cle) : 'À classer')
export const couleur = (cle: CleCategorie | 'a_confirmer') => (cle === 'a_confirmer' ? 'var(--rose-fonce)' : `var(--tir-${estCle(cle) ? cle : 'divers'})`)
export const rangDe = (cle: CleCategorie, categories?: Categorie[] | null) => categories?.find((c) => c.key === cle)?.position ?? CLES.indexOf(cle)

export const trier = (periodes: Periode[]) => periodes.toSorted((a, b) => a.start.localeCompare(b.start))

export function voisines(periodes: Periode[], id: string | undefined) {
  const liste = trier(periodes)
  const i = id ? liste.findIndex((p) => p.id === id) : liste.length - 1
  return { courante: liste[i] ?? null, precedente: i > 0 ? liste[i - 1] : null, suivante: i >= 0 && i < liste.length - 1 ? liste[i + 1] : null }
}

export function milieu(p: Pick<Periode, 'start' | 'end'>): string {
  const a = lire(p.start)
  const b = lire(p.end)
  if (!a || !b) return p.start
  return iso(new Date((a.getTime() + b.getTime()) / 2))
}

export const titreDe = (p: Periode) => majuscule(p.label?.trim() || moisLong(milieu(p)))
export const abregeDe = (p: Periode) => majuscule(moisCourt(milieu(p)))
export const moisDe = (p: Periode) => moisSeul(milieu(p))

export interface Ligne { key: CleCategorie; nom: string; montant: number; part: number | null; precedent: number | null; ecart: number | null }

export function lignes(resume: Resume, periodePrecedente: Resume | null, categories?: Categorie[] | null): Ligne[] {
  const precedent = resume.previous?.same_day ?? periodePrecedente
  const avant = new Map(precedent?.categories.map((c) => [c.key, c.amount]) ?? [])
  const connu = resume.previous !== null && precedent !== null
  const res: Ligne[] = resume.categories.map((c) => {
    const p = connu ? (avant.get(c.key) ?? 0) : null
    return { key: c.key, nom: c.name || nomDe(c.key, categories), montant: c.amount, part: c.share_bp, precedent: p, ecart: p === null ? null : c.amount - p }
  })
  if (connu && precedent) {
    for (const c of precedent.categories) if (c.amount !== 0 && !res.some((l) => l.key === c.key)) res.push({ key: c.key, nom: c.name || nomDe(c.key, categories), montant: 0, part: 0, precedent: c.amount, ecart: -c.amount })
  }
  return res.sort((a, b) => b.montant - a.montant || rangDe(a.key, categories) - rangDe(b.key, categories))
}

export const ecartTotal = (r: Resume) => r.previous?.same_day?.difference ?? r.previous?.difference ?? null

export function repere(r: Resume): { colonne: string; phrase: string } | null {
  const avant = r.previous
  if (!avant) return null
  if (avant.same_day) return { colonne: `au ${leJour(avant.same_day.date)}`, phrase: `au ${jourMois(avant.same_day.date)}` }
  return { colonne: `écart ${moisCourt(milieu(avant.period))}`, phrase: moisDe(avant.period) }
}

export function comparaison(ecart: number, phrase: string): string {
  const aDate = phrase.startsWith('au ')
  if (ecartRond(ecart) === '=') return aDate ? `Comme ${phrase}` : `Comme en ${phrase}`
  return `${ecartRond(ecart)} par rapport ${aDate ? phrase : `à ${phrase}`}`
}

export const texteMoyenne = (mois: number) => (mois > 1 ? `moyenne des ${mois} derniers mois` : 'le mois précédent')

export const RAYON = 76
export const CIRCONFERENCE = 2 * Math.PI * RAYON
export const ESPACE = 2

export interface Segment { key: CleCategorie | 'a_confirmer'; montant: number }
export interface Arc { key: CleCategorie | 'a_confirmer'; dash: string; offset: string; longueur: number }

export function arcs(segments: Segment[]): Arc[] {
  const utiles = segments.filter((s) => s.montant > 0)
  const total = utiles.reduce((n, s) => n + s.montant, 0)
  if (!total) return []
  let cumul = 0
  return utiles.map((s) => {
    const l = (CIRCONFERENCE * s.montant) / total
    const trait = utiles.length === 1 ? l : Math.max(l - ESPACE, 0.8)
    const arc = { key: s.key, dash: `${trait.toFixed(1)} ${(CIRCONFERENCE - trait).toFixed(1)}`, offset: (-cumul).toFixed(1), longueur: l }
    cumul += l
    return arc
  })
}

export const segmentsDe = (liste: Ligne[], resume: Resume): Segment[] => [...liste.map((l) => ({ key: l.key, montant: l.montant })), { key: 'a_confirmer' as const, montant: resume.to_confirm.amount }]

export function descriptionAnneau(liste: Ligne[], resume: Resume): string {
  const parts = liste.filter((l) => l.montant > 0).map((l) => `${l.nom} ${eurosRonds(l.montant)}`)
  if (resume.to_confirm.amount > 0) parts.push(`à classer ${eurosRonds(resume.to_confirm.amount)}`)
  return `Répartition des dépenses${resume.period ? ` de ${resume.period.label}` : ''} : ${parts.length ? parts.join(', ') : 'aucune dépense'}`
}

export interface Jour { jour: string; operations: Operation[] }

export function parJour(operations: Operation[]): Jour[] {
  const jours: Jour[] = []
  for (const o of operations.toSorted((a, b) => b.counted_date.localeCompare(a.counted_date) || b.id - a.id)) {
    const dernier = jours.at(-1)
    if (dernier?.jour === o.counted_date) dernier.operations.push(o)
    else jours.push({ jour: o.counted_date, operations: [o] })
  }
  return jours
}

export const titreOperation = (o: Pick<Operation, 'merchant_name' | 'merchant' | 'label'>) => o.merchant_name?.trim() || o.merchant?.trim() || o.label
export const initiale = (texte: string) => (texte.trim().match(/[\p{L}\p{N}]/u)?.[0] ?? '?').toUpperCase()

export interface Moyennee { montant: number; mois: number }

export function moyenneHistorique(points: PointHistorique[]): Moyennee | null {
  const completes = points.filter((p) => p.complete)
  const base = completes.length ? completes : points
  if (!base.length) return null
  return { montant: Math.round(base.reduce((n, p) => n + p.total, 0) / base.length), mois: base.length }
}

export const montantDans = (p: PointHistorique, cle: CleCategorie | 'a_confirmer') => (cle === 'a_confirmer' ? p.to_confirm : (p.categories.find((c) => c.key === cle)?.amount ?? 0))

export function moyenneAvant(points: PointHistorique[], cle: CleCategorie | 'a_confirmer', debut: string, nombre = 3): Moyennee | null {
  const avant = points.filter((p) => p.complete && p.start < debut).slice(-nombre)
  if (!avant.length) return null
  return { montant: Math.round(avant.reduce((n, p) => n + montantDans(p, cle), 0) / avant.length), mois: avant.length }
}

export const hauteur = (montant: number, max: number) => (max > 0 && montant > 0 ? Math.max(2, Math.round((montant / max) * 1000) / 10) : 0)

export interface Mouvement { key: CleCategorie; nom: string; ecart: number }

export function mouvements(points: PointHistorique[], categories?: Categorie[] | null, nombre = 3, seuil = 1000): Mouvement[] {
  const completes = points.filter((p) => p.complete)
  if (completes.length < 4) return []
  const moitie = Math.floor(completes.length / 2)
  const debut = completes.slice(0, moitie)
  const fin = completes.slice(completes.length - moitie)
  const moyenne = (liste: PointHistorique[], cle: CleCategorie) => liste.reduce((n, p) => n + montantDans(p, cle), 0) / liste.length
  const cles = new Set(completes.flatMap((p) => p.categories.map((c) => c.key)))
  return [...cles].map((key) => ({ key, nom: nomDe(key, categories), ecart: Math.round(moyenne(fin, key) - moyenne(debut, key)) }))
    .filter((m) => Math.abs(m.ecart) >= seuil)
    .sort((a, b) => Math.abs(b.ecart) - Math.abs(a.ecart) || rangDe(a.key, categories) - rangDe(b.key, categories))
    .slice(0, nombre)
}

export const eurosCompacts = (centimes: number) => (centimes % 100 === 0 ? eurosRonds(centimes) : euros(centimes))

export interface LigneAbonnement { id: string; nom: string; info: string; montant: string; cadence: string }
export interface GroupeAbonnements { titre: string; lignes: LigneAbonnement[] }

export function groupesAbonnements(liste: Abonnement[], categories?: Categorie[] | null): GroupeAbonnements[] {
  const groupe = (cadence: Abonnement['cadence']) => liste.filter((a) => a.cadence === cadence).toSorted((a, b) => b.monthly - a.monthly || a.name.localeCompare(b.name))
  const quand = (a: Abonnement, premier: boolean) => (a.cadence === 'yearly' ? `en ${moisSeul(a.next)}` : `${premier ? 'prochain ' : ''}le ${leJour(a.next)}`)
  const ligne = (a: Abonnement, i: number): LigneAbonnement => ({
    id: `${a.cadence}-${i}`, nom: a.name, info: [a.category_name ?? (a.category ? nomDe(a.category, categories) : ''), quand(a, i === 0)].filter(Boolean).join(' · '),
    montant: euros(a.amount), cadence: a.cadence === 'yearly' ? `${eurosCompacts(a.monthly)} / mois` : 'mensuel',
  })
  return [{ titre: 'Chaque mois', lignes: groupe('monthly').map(ligne) }, { titre: 'Chaque année', lignes: groupe('yearly').map(ligne) }].filter((g) => g.lignes.length)
}

export interface Carte { operation: OperationQuestion; question: Question }

export const cartesDe = (questions: Question[]): Carte[] => questions.flatMap((question) => question.operations.map((operation) => ({ operation, question })))

export const demanderParDefaut = (q: Question) => q.reason === 'ambigu'

export function raisonDe(q: Question): string {
  if (q.reason === 'naf_ambigu') return 'Ce commerce vend plusieurs choses.'
  if (q.reason === 'ambigu') return 'Tu as demandé à classer chaque dépense de ce commerçant.'
  if (q.reason === 'introuvable') return 'Tirelire ne connaît pas ce commerçant.'
  if (q.reason === 'sans_commercant') return 'La banque ne dit pas à qui tu as payé.'
  return 'Tirelire n’a pas pu deviner la catégorie.'
}

export function porteeReponse(demander: boolean, nombre: number): string {
  if (demander) return 'Tirelire te redemandera à chaque fois.'
  return nombre > 1 ? `Ta réponse vaudra pour ses ${nombre} dépenses, et pour les prochaines.` : 'Ta réponse vaudra aussi pour les prochaines.'
}

const simple = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().trim()

export function precision(o: Pick<Operation, 'merchant_name' | 'merchant' | 'label' | 'category_source'>): string {
  if (o.category_source === 'manuelle') return 'classée par toi'
  const brut = o.merchant?.trim() || o.label
  return simple(brut) === simple(titreOperation(o)) ? '' : brut
}

export const abonnementsSeuls = (liste: Abonnement[]) => liste.filter((a) => a.category === 'abonnements').reduce((n, a) => n + a.monthly, 0)

export function apresReponse(cartes: Carte[], faites: ReadonlySet<number>, carte: Carte, portee: 'operation' | 'merchant'): Set<number> {
  const res = new Set(faites)
  res.add(carte.operation.id)
  if (portee === 'merchant' && carte.question.merchant_id !== null) for (const c of cartes) if (c.question.merchant_id === carte.question.merchant_id) res.add(c.operation.id)
  return res
}

export const restantes = (cartes: Carte[], faites: ReadonlySet<number>) => cartes.filter((c) => !faites.has(c.operation.id))

export function portees(demander: boolean, q: Question): { portee: 'operation' | 'merchant'; marquer: boolean } {
  if (q.merchant_id === null) return { portee: 'operation', marquer: false }
  return demander ? { portee: 'operation', marquer: q.reason !== 'ambigu' } : { portee: 'merchant', marquer: false }
}
