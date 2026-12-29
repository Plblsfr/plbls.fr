import type { Page, Route } from '@playwright/test'
import { simuler, type Profil } from './faux-sablier'
import type { CleCategorie, ModePeriode, Operation, Periode, Releve } from '../src/sections/tirelire/api'
import { CATEGORIES } from '../src/sections/tirelire/essais'
import { DEPENSES, NOMS } from '../src/sections/tirelire/calculs'

export const TIRELIRE = 'http://tirelire.test'
export const PORT = 4179

type Raison = 'naf_ambigu' | 'introuvable' | null
interface Commercant { id: number; name: string; category: CleCategorie | null; ambiguous: boolean; raison: Raison; suggestion: CleCategorie | null }
type Op = Operation & { mois: string }

const jj = (n: number) => String(n).padStart(2, '0')
const jourDe = (a: number, m: number, j: number) => `${a}-${jj(m)}-${jj(j)}`
const finDe = (a: number, m: number) => new Date(Date.UTC(a, m, 0)).getUTCDate()
const MOIS = ['janvier', 'février', 'mars', 'avril', 'mai', 'juin', 'juillet', 'août', 'septembre', 'octobre', 'novembre', 'décembre']
export const CONNU = '2026-11-26'
export const MOIS_DISPO = Array.from({ length: 12 }, (_, i) => { const d = new Date(Date.UTC(2025, 11 + i, 1)); return `${d.getUTCFullYear()}-${jj(d.getUTCMonth() + 1)}` })

const COMMERCANTS: [string, CleCategorie | null, Raison, CleCategorie | null][] = [
  ['Logis Breton', 'logement', null, null], ['Atelier Méridien', 'revenus', null, null], ['Livret Exemple', 'epargne', null, null], ['Marché Colline', 'courses', null, null],
  ['Boulangerie du Pont', 'courses', null, null], ['Bistrot Lune', 'restaurants', null, null], ['Garage Ouest', 'transport', null, null], ['Box Exemple', 'abonnements', null, null],
  ['Mobile Exemple', 'abonnements', null, null], ['Streamo', 'abonnements', null, null], ['Cinéma Le Phare', 'loisirs', null, null], ['Salle Forme', 'loisirs', null, null],
  ['Pharmacie des Quais', 'sante', null, null], ['Frais bancaires', 'impots_banque', null, null], ['Librairie des Quais', 'shopping', null, null], ['Assurance Route', 'transport', null, null],
  ['Relais Plerneuf', null, 'naf_ambigu', 'transport'], ['Sarl Kerjean', null, 'introuvable', null],
]

function operationsDu(mois: string, releve: number, suivant: () => number, commercants: Commercant[]): Op[] {
  const [a, m] = mois.split('-').map(Number)
  const i = MOIS_DISPO.indexOf(mois)
  const dernier = mois === '2026-11' ? 26 : finDe(a, m)
  const res: Op[] = []
  const ajouter = (nom: string, j: number, montant: number, sens: 'debit' | 'credit' = 'debit', type: Operation['type'] = 'carte') => {
    if (j > dernier) return
    const c = commercants.find((x) => x.name === nom)!
    const date = jourDe(a, m, j)
    const brut = `${nom.toUpperCase()} VILLENEUVE`
    res.push({
      id: suivant(), statement_id: releve, account_id: 1, date, value_date: date, purchase_date: type === 'carte' ? date : null, counted_date: date, section: sens === 'credit' ? 'VIREMENTS RECUS' : type === 'carte' ? 'PAIEMENTS PAR CARTE' : 'VIREMENTS EMIS ET PRELEVEMENTS',
      type, label: type === 'carte' ? `CARTE ${jj(j)}/${jj(m)} ${brut}` : `${type === 'prelevement' ? 'PRLV' : 'VIR'} ${nom.toUpperCase()}`, details: [], merchant: type === 'carte' ? brut : null, amount: montant, direction: sens,
      merchant_id: c.id, merchant_name: c.name, merchant_ambiguous: c.ambiguous, category: c.category, category_source: c.category ? 'commercant' : null, mois,
    })
  }
  ajouter('Salle Forme', 1, 3490, 'debit', 'prelevement')
  ajouter('Livret Exemple', 2, 20_000, 'debit', 'virement')
  ajouter('Box Exemple', 3, 2999, 'debit', 'prelevement')
  ajouter('Logis Breton', 5, 78_000, 'debit', 'prelevement')
  ajouter('Frais bancaires', 6, 250, 'debit', 'cotisation')
  ajouter('Mobile Exemple', 12, 1999, 'debit', 'prelevement')
  ajouter('Streamo', 20, 1349, 'debit', 'prelevement')
  ajouter('Atelier Méridien', 25, 264_000, 'credit', 'virement')
  for (const [k, j] of [7, 14, 21, 24].entries()) ajouter('Marché Colline', j, 8_200 + ((i * 7 + k * 13) % 9) * 500)
  for (const j of [4, 11, 19]) ajouter('Boulangerie du Pont', j, 680)
  for (const [k, j] of [9, 16, 23].entries()) if (k < 2 || i >= 6) ajouter('Bistrot Lune', j, 2_400 + ((i + k) % 5) * 600 + (i >= 6 ? 900 : 0))
  ajouter('Garage Ouest', 10, i >= 6 ? 5_400 : 6_800)
  ajouter('Cinéma Le Phare', 15, 950)
  if (i % 3 === 1) ajouter('Pharmacie des Quais', 17, 1_520)
  if (i % 2 === 0) ajouter('Librairie des Quais', 13, 1_890 + i * 100)
  if (m === 1) ajouter('Frais bancaires', 8, 4_500, 'debit', 'cotisation')
  if (m === 3) ajouter('Assurance Route', 2, 61_200, 'debit', 'prelevement')
  if (mois === '2026-11') {
    ajouter('Relais Plerneuf', 18, 1_240)
    ajouter('Relais Plerneuf', 21, 5_890)
    ajouter('Sarl Kerjean', 22, 2_300)
  }
  return res
}

export function serveurTirelire(avecReleves = false) {
  let id = 1000
  const srv = {
    acces: true,
    arrete: false,
    reglage: { period: 'calendaire' as ModePeriode, start_day: null as number | null },
    commercants: COMMERCANTS.map(([name, category, raison, suggestion], i): Commercant => ({ id: i + 1, name, category, ambiguous: false, raison, suggestion })),
    releves: [] as Releve[],
    operations: [] as Op[],
    fichiers: new Map<string, number>(),
    appels: [] as { methode: string; chemin: string; requete: string; corps?: unknown }[],
    banque: { enabled: true, liaisons: [] as Record<string, unknown>[], ajout: 0 },
    importerMois(mois: string): Releve {
      const [a, m] = mois.split('-').map(Number)
      const rid = 100 + MOIS_DISPO.indexOf(mois)
      const ops = operationsDu(mois, rid, () => id++, srv.commercants)
      const debits = ops.filter((o) => o.direction === 'debit').reduce((s, o) => s + o.amount, 0)
      const credits = ops.filter((o) => o.direction === 'credit').reduce((s, o) => s + o.amount, 0)
      const fin = mois === '2026-11' ? CONNU : jourDe(a, m, finDe(a, m))
      const prec = new Date(Date.UTC(a, m - 1, 0)).toISOString().slice(0, 10)
      const r: Releve = {
        id: rid, account_id: 1, number: m, year: a, from: prec, to: fin, old_balance: 300_000, new_balance: 300_000 - debits + credits, total_debits: debits, total_credits: credits, operations: ops.length, pages: 3,
        sha256: String(rid).padStart(64, '0'), checks: { total_debits: { expected: debits, read: debits }, total_credits: { expected: credits, read: credits }, new_balance: { expected: 300_000 - debits + credits, read: 300_000 - debits + credits }, operations: ops.length, unrecognized_lines: 0 },
        imported_at: '2026-11-27T08:00:00Z',
      }
      srv.releves = [...srv.releves, r].sort((x, y) => y.to.localeCompare(x.to))
      srv.operations.push(...ops)
      srv.appliquer()
      return r
    },
    appliquer() {
      for (const o of srv.operations) {
        const c = srv.commercants.find((x) => x.id === o.merchant_id)!
        o.merchant_ambiguous = c.ambiguous
        if (o.category_source === 'manuelle') continue
        const cat = c.ambiguous ? null : c.category
        o.category = cat
        o.category_source = cat ? 'commercant' : null
      }
    },
    connu: () => srv.releves.reduce<string | null>((m, r) => (!m || r.to > m ? r.to : m), null),
    debutDe(date: string): string {
      const [a, m, j] = date.split('-').map(Number)
      const n = srv.reglage.period === 'jour' ? srv.reglage.start_day ?? 1 : srv.reglage.period === 'paie' ? 25 : 1
      if (j >= n) return jourDe(a, m, n)
      const d = new Date(Date.UTC(a, m - 2, n))
      return d.toISOString().slice(0, 10)
    },
    periodes(): Periode[] {
      if (!srv.operations.length) return []
      const connu = srv.connu()!
      const premier = srv.operations.map((o) => o.counted_date).sort()[0]
      const res: Periode[] = []
      let debut = srv.debutDe(premier)
      while (debut <= connu) {
        const [a, m, j] = debut.split('-').map(Number)
        const suivant = srv.reglage.period === 'calendaire' ? jourDe(m === 12 ? a + 1 : a, m === 12 ? 1 : m + 1, 1) : new Date(Date.UTC(a, m, j)).toISOString().slice(0, 10)
        const fin = new Date(Date.parse(suivant) - 86_400_000).toISOString().slice(0, 10)
        const [fa, fm, fj] = fin.split('-').map(Number)
        const label = srv.reglage.period === 'calendaire' ? `${MOIS[m - 1]} ${a}` : `${j === 1 ? '1er' : j} ${MOIS[m - 1]}${fa !== a ? ` ${a}` : ''} – ${fj === 1 ? '1er' : fj} ${MOIS[fm - 1]} ${fa}`
        res.push({ id: debut, start: debut, end: fin, label, current: fin > connu, complete: fin <= connu })
        debut = suivant
      }
      return res.reverse()
    },
    dans: (p: Periode) => srv.operations.filter((o) => o.counted_date >= p.start && o.counted_date <= p.end),
    resume(p: Periode) {
      const ops = srv.dans(p)
      const net = (cle: CleCategorie) => ops.filter((o) => o.category === cle).reduce((s, o) => s + (o.direction === 'debit' ? o.amount : -o.amount), 0)
      const parts = DEPENSES.map((key) => ({ key, amount: net(key), operations: ops.filter((o) => o.category === key).length })).filter((c) => c.operations > 0)
      const sans = ops.filter((o) => o.category === null && o.direction === 'debit')
      const aConfirmer = sans.reduce((s, o) => s + o.amount, 0)
      const total = parts.reduce((s, c) => s + c.amount, 0) + aConfirmer
      const part = (m: number) => (total > 0 ? Math.round((m * 10_000) / total) : null)
      return {
        total, aConfirmer, sans: sans.length,
        categories: parts.sort((x, y) => y.amount - x.amount).map((c) => ({ key: c.key, name: NOMS[c.key], amount: c.amount, share_bp: part(c.amount), operations: c.operations })),
        income: -net('revenus'), savings: net('epargne'), part,
      }
    },
    questions: () => srv.operations.filter((o) => o.category === null).length,
  }
  if (avecReleves) for (const m of MOIS_DISPO) srv.importerMois(m)
  return srv
}

export type Tirelire = ReturnType<typeof serveurTirelire>

function importer(srv: Tirelire, fichier: string) {
  if (/refus/.test(fichier)) {
    return { file: fichier, status: 'rejected', error: { code: 'checks_failed', message: 'contrôle du relevé en échec', missing: [], gaps: [{ check: 'total_debits', expected: 239_125, read: 231_845 }, { check: 'new_balance', expected: 615_400, read: 622_680 }], unrecognized_lines: [{ page: 2, text: '12/08 CB*0000 RETR.DAB 60,0O' }] } }
  }
  const mois = /(\d{4}-\d{2})/.exec(fichier)?.[1]
  if (!mois || !MOIS_DISPO.includes(mois)) return { file: fichier, status: 'rejected', error: { code: 'unknown_format', message: 'format inconnu' } }
  const deja = srv.releves.find((r) => r.id === 100 + MOIS_DISPO.indexOf(mois))
  if (deja) return { file: fichier, status: 'already_imported', statement: deja }
  srv.fichiers.set(fichier, 100 + MOIS_DISPO.indexOf(mois))
  return { file: fichier, status: 'imported', statement: srv.importerMois(mois) }
}

export async function simulerTirelire(page: Page, p: Profil & { tirelire?: boolean } = {}, srv: Tirelire = serveurTirelire()) {
  await simuler(page, { acces: false, ...p }, undefined, PORT)
  const origine = `http://localhost:${PORT}`
  const cors = { 'access-control-allow-origin': origine, 'access-control-allow-credentials': 'true' }
  const json = (route: Route, body: unknown, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(body), headers: cors })
  srv.acces = p.tirelire !== false
  await page.route(`${TIRELIRE}/**`, (route) => {
    const req = route.request()
    if (req.method() === 'OPTIONS') return route.fulfill({ status: 204, headers: { ...cors, 'access-control-allow-headers': '*', 'access-control-allow-methods': '*' } })
    if (srv.arrete) return route.abort('connectionrefused')
    const url = new URL(req.url())
    const methode = req.method()
    const corps = () => (req.postDataJSON() ?? {}) as Record<string, unknown>
    srv.appels.push({ methode, chemin: url.pathname, requete: url.search, corps: methode !== 'GET' && methode !== 'DELETE' && url.pathname !== '/statements/import' ? corps() : undefined })
    const inconnu = () => json(route, { error: 'not_found', message: 'introuvable' }, 404)
    if (url.pathname === '/me') return json(route, { sub: 'kc-moi', name: 'Camille', email: '', permissions: { access: srv.acces, bank: true }, limits: { file_bytes: 8 << 20, upload_bytes: 32 << 20, files: 24 } })
    if (!srv.acces) return json(route, { error: 'forbidden', message: 'permission tirelire:access manquante' }, 403)
    if (url.pathname === '/accounts') return json(route, { accounts: srv.releves.length ? [{ id: 1, bank: 'cmb', iban: 'FR00 0000 0000 0000 0000 0000 000', bic: null, number: null, reference: null, holder: 'Camille Exemple', savings: false, statements: srv.releves.length }] : [] })
    if (url.pathname === '/categories') return json(route, { categories: CATEGORIES })
    if (url.pathname === '/bank/links' && methode === 'GET') return json(route, { enabled: srv.banque.enabled, links: srv.banque.liaisons })
    if (url.pathname === '/bank/banks') return json(route, { banks: ['Banque Exemple', 'Crédit Mutuel de Bretagne', 'Société Générale'].map((name) => ({ name, country: 'FR', logo: null, bic: null, beta: false })) })
    if (url.pathname === '/bank/links' && methode === 'POST') return json(route, { url: `http://banque.test/auth?banque=${encodeURIComponent((corps() as { bank: string }).bank)}` })
    const lien = /^\/bank\/links\/(\d+)(\/sync)?$/.exec(url.pathname)
    if (lien) {
      const l = srv.banque.liaisons.find((x) => x.id === Number(lien[1]))
      if (!l) return inconnu()
      if (methode === 'DELETE') {
        srv.banque.liaisons = srv.banque.liaisons.filter((x) => x !== l)
        return route.fulfill({ status: 204, headers: cors })
      }
      l.synced_at = '2026-12-01T12:00:00Z'
      return json(route, { link: l, added: srv.banque.ajout, questions: srv.questions() })
    }
    if (url.pathname === '/statements' && methode === 'GET') return json(route, { statements: srv.releves })
    if (url.pathname === '/statements/import') {
      const brut = req.postDataBuffer()?.toString('latin1') ?? ''
      const fichiers = [...brut.matchAll(/name="file"; filename="([^"]+)"/g)].map((m) => Buffer.from(m[1], 'latin1').toString('utf8'))
      const results = fichiers.map((f) => importer(srv, f))
      return json(route, { results, questions: srv.questions() })
    }
    const suppression = /^\/statements\/(\d+)$/.exec(url.pathname)
    if (suppression && methode === 'DELETE') {
      const rid = Number(suppression[1])
      if (!srv.releves.some((r) => r.id === rid)) return inconnu()
      srv.releves = srv.releves.filter((r) => r.id !== rid)
      srv.operations = srv.operations.filter((o) => o.statement_id !== rid)
      return route.fulfill({ status: 204, headers: cors })
    }
    if (url.pathname === '/settings') {
      if (methode === 'PUT') {
        const c = corps() as { period: ModePeriode; start_day: number | null }
        if (c.period === 'jour' && !(c.start_day && c.start_day >= 1 && c.start_day <= 28)) return json(route, { error: 'invalid', message: 'start_day' }, 400)
        srv.reglage = { period: c.period, start_day: c.period === 'jour' ? c.start_day : null }
      }
      return json(route, srv.reglage)
    }
    const periodes = srv.periodes()
    const trouver = () => {
      const q = url.searchParams.get('period')
      return q ? periodes.find((p) => p.start <= q && q <= p.end) ?? null : periodes[0] ?? null
    }
    if (url.pathname === '/periods') return json(route, { periods: periodes, known_through: srv.connu() })
    if (url.pathname === '/summary') {
      const p = trouver()
      if (!p) return periodes.length ? inconnu() : json(route, { period: null, known_through: null, questions: 0, total: 0, previous: null, average: null, categories: [], to_confirm: { key: 'a_confirmer', name: 'À classer', amount: 0, share_bp: null, operations: 0 }, income: 0, savings: 0 })
      const r = srv.resume(p)
      const i = periodes.indexOf(p)
      const avant = periodes[i + 1]
      const ref = avant ? srv.resume(avant).total : 0
      const moyennes = periodes.slice(i + 1).filter((x) => x.complete).slice(0, 3)
      const moy = moyennes.length ? Math.round(moyennes.reduce((s, x) => s + srv.resume(x).total, 0) / moyennes.length) : 0
      const jour = p.current && avant ? new Date(Date.parse(avant.start) + Date.parse(srv.connu()!) - Date.parse(p.start)).toISOString().slice(0, 10) : null
      let memeJour: Record<string, unknown> | undefined
      if (avant && jour) {
        const date = [jour, avant.end].sort()[0]
        const m = srv.resume({ ...avant, end: date })
        memeJour = { date, total: m.total, difference: r.total - m.total, change_bp: null, categories: m.categories, to_confirm: { key: 'a_confirmer', name: 'À classer', amount: m.aConfirmer, share_bp: m.part(m.aConfirmer), operations: m.sans } }
      }
      return json(route, {
        period: p, known_through: srv.connu(), questions: srv.questions(), total: r.total,
        previous: avant ? { period: avant, total: ref, difference: r.total - ref, change_bp: ref > 0 ? Math.round(((r.total - ref) * 10_000) / ref) : null, same_day: memeJour } : null,
        average: moyennes.length ? { periods: moyennes.map((x) => x.id), total: moy, difference: r.total - moy, change_bp: moy > 0 ? Math.round(((r.total - moy) * 10_000) / moy) : null } : null,
        categories: r.categories, to_confirm: { key: 'a_confirmer', name: 'À classer', amount: r.aConfirmer, share_bp: r.part(r.aConfirmer), operations: r.sans }, income: r.income, savings: r.savings,
      })
    }
    const detail = /^\/summary\/categories\/([a-z_]+)$/.exec(url.pathname)
    if (detail) {
      const cle = detail[1]
      const p = trouver()
      const cat = cle === 'a_confirmer' ? { key: 'a_confirmer', name: 'À classer', kind: null } : CATEGORIES.find((c) => c.key === cle)
      if (!p || !cat) return inconnu()
      const ops = srv.dans(p).filter((o) => (cle === 'a_confirmer' ? o.category === null && o.direction === 'debit' : o.category === cle)).sort((a, b) => b.counted_date.localeCompare(a.counted_date) || b.id - a.id)
      const total = ops.reduce((s, o) => s + (o.direction === 'debit' ? o.amount : -o.amount), 0)
      return json(route, { category: cat, period: p, total: cle === 'revenus' ? -total : total, operations: ops.map(({ mois: _m, ...o }) => o) })
    }
    if (url.pathname === '/operations' && methode === 'GET') {
      const q = (url.searchParams.get('q') ?? '').toLowerCase()
      const trouvees = srv.operations.filter((o) => o.merchant_name?.toLowerCase().includes(q)).sort((a, b) => b.counted_date.localeCompare(a.counted_date) || b.id - a.id).slice(0, 50)
      return json(route, { operations: trouvees.map(({ mois: _m, ...o }) => o) })
    }
    if (url.pathname === '/history') {
      return json(route, {
        periods: periodes.slice(0, 12).reverse().map((p) => {
          const r = srv.resume(p)
          return { ...p, total: r.total, categories: DEPENSES.map((key) => ({ key, amount: r.categories.find((c) => c.key === key)?.amount ?? 0 })), to_confirm: r.aConfirmer, income: r.income, savings: r.savings }
        }),
        known_through: srv.connu(),
      })
    }
    if (url.pathname === '/subscriptions') {
      const mensuels: [number, number, string][] = [[1, 78_000, '2026-12-05'], [12, 3490, '2026-12-01'], [8, 2999, '2026-12-03'], [9, 1999, '2026-12-12'], [10, 1349, '2026-12-20']]
      const annuels: [number, number, string][] = [[16, 61_200, '2027-03-02'], [14, 4_500, '2027-01-08']]
      const ligne = (cadence: 'monthly' | 'yearly') => ([mid, amount, next]: [number, number, string]) => {
        const c = srv.commercants.find((x) => x.id === mid)!
        return { merchant_id: mid, name: c.name, category: c.category, category_name: c.category ? NOMS[c.category] : null, cadence, amount, occurrences: cadence === 'monthly' ? 12 : 2, first: '2025-12-01', last: '2026-11-20', next, monthly: cadence === 'monthly' ? amount : Math.round(amount / 12) }
      }
      const subs = srv.releves.length >= 3 ? [...mensuels.map(ligne('monthly')), ...annuels.map(ligne('yearly'))].sort((a, b) => b.monthly - a.monthly) : []
      return json(route, { subscriptions: subs, monthly_total: subs.reduce((s, x) => s + x.monthly, 0), known_through: srv.connu() })
    }
    if (url.pathname === '/questions') {
      const groupes = new Map<number, Op[]>()
      for (const o of srv.operations.filter((x) => x.category === null).sort((a, b) => b.counted_date.localeCompare(a.counted_date))) groupes.set(o.merchant_id!, [...(groupes.get(o.merchant_id!) ?? []), o])
      const questions = [...groupes.entries()].map(([mid, ops]) => {
        const c = srv.commercants.find((x) => x.id === mid)!
        return { merchant_id: mid, merchant_name: c.name, reason: c.ambiguous ? 'ambigu' : c.raison ?? 'introuvable', suggestion: c.ambiguous ? (c.category ?? c.suggestion) : c.suggestion, count: ops.length, operations: ops.map((o) => ({ id: o.id, date: o.counted_date, amount: o.amount, direction: o.direction, type: o.type, label: o.label })) }
      })
      return json(route, { questions, total: srv.questions() })
    }
    const reponse = /^\/(questions|operations)\/(\d+)(\/category)?$/.exec(url.pathname)
    if (reponse && (methode === 'POST' || methode === 'PUT')) {
      const o = srv.operations.find((x) => x.id === Number(reponse[2]))
      if (!o) return inconnu()
      const { mois: _a, ...vueAvant } = o
      const c = corps() as { category: CleCategorie | null; scope?: 'operation' | 'merchant' }
      const m = srv.commercants.find((x) => x.id === o.merchant_id)!
      const before = { ...vueAvant, merchant_category: m.category }
      if (c.scope === 'merchant') {
        m.category = c.category
        m.ambiguous = false
        for (const x of srv.operations) if (x.merchant_id === m.id && x.category_source !== 'manuelle') { x.category = c.category; x.category_source = 'commercant' }
      }
      o.category = c.category
      o.category_source = c.category ? 'manuelle' : null
      srv.appliquer()
      const { mois: _m, ...vue } = o
      return json(route, { operation: vue, before, questions: srv.questions() })
    }
    const marchand = /^\/merchants\/(\d+)$/.exec(url.pathname)
    if (marchand && methode === 'PATCH') {
      const m = srv.commercants.find((x) => x.id === Number(marchand[1]))
      if (!m) return inconnu()
      const c = corps() as { ambiguous?: boolean; category?: CleCategorie | null }
      if (c.category !== undefined) m.category = c.category
      if (c.ambiguous !== undefined) m.ambiguous = c.ambiguous
      srv.appliquer()
      return json(route, { merchant: { id: m.id, name: m.name, category: m.category, ambiguous: m.ambiguous, suggestion: m.suggestion, naf: null, operations: srv.operations.filter((o) => o.merchant_id === m.id).length }, questions: srv.questions() })
    }
    return json(route, { error: 'not_found', message: 'route inconnue' }, 404)
  })
  return srv
}
