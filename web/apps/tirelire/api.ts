import { ApiError, requestAt } from '../../socle/http'
import { config } from '../../socle/lib/config'

export const TIRELIRE_URL = config.tirelireUrl
export const tirelireOn = () => !!TIRELIRE_URL

export interface LimitesEnvoi { file_bytes: number; upload_bytes: number; files: number }
export interface TirelireMe { sub: string; name: string; email: string; permissions: { access: boolean }; limits: LimitesEnvoi }

export type Sens = 'debit' | 'credit'
export type CleCategorie = 'logement' | 'courses' | 'restaurants' | 'transport' | 'sante' | 'abonnements' | 'loisirs' | 'shopping' | 'impots_banque' | 'divers' | 'revenus' | 'epargne'
export type Genre = 'depense' | 'revenus' | 'epargne'
export interface Categorie { key: CleCategorie; name: string; kind: Genre; position: number }

export interface Compte { id: number; bank: string; iban: string; bic: string | null; number: string | null; reference: string | null; holder: string | null; savings: boolean; name: string; link_id: number | null; synced_from: string | null; synced_through: string | null; statements: number }

export interface Banque { name: string; country: string; logo: string | null; bic: string | null; beta: boolean }
export type EtatLiaison = 'active' | 'expiree' | 'revoquee'
export interface CompteLie { id: number; iban: string; name: string; synced_from: string | null; synced_through: string | null; operations: number }
export interface Liaison { id: number; bank: string; country: string; valid_until: string; state: EtatLiaison; synced_at: string | null; error: string | null; created_at: string; accounts: CompteLie[] }
export interface Liaisons { enabled: boolean; links: Liaison[] }
export interface Synchro { link: Liaison; added: number; questions: number }

export type Controle = 'total_debits' | 'total_credits' | 'new_balance'
export interface Lecture { expected: number; read: number }
export interface Ecart extends Lecture { check: Controle }
export interface LigneInconnue { page: number; text: string }
export interface Rapport { total_debits: Lecture; total_credits: Lecture; new_balance: Lecture; operations: number; unrecognized_lines: number }

export interface Releve {
  id: number
  account_id: number
  number: number
  year: number
  from: string
  to: string
  old_balance: number
  new_balance: number
  total_debits: number
  total_credits: number
  operations: number
  pages: number
  sha256: string
  checks: Rapport
  imported_at: string
}

export type CodeRefus = 'not_a_pdf' | 'unreadable_pdf' | 'too_large' | 'unknown_format' | 'conflict' | 'checks_failed'
export interface Refus { code: CodeRefus | (string & {}); message: string; missing?: string[]; gaps?: Ecart[]; unrecognized_lines?: LigneInconnue[] }

export type ResultatImport =
  | { file: string; status: 'imported'; statement: Releve }
  | { file: string; status: 'already_imported'; statement: Releve }
  | { file: string; status: 'rejected'; error: Refus }

export interface ReponseImport { results: ResultatImport[]; questions: number }

export type TypeOperation = 'carte' | 'prelevement' | 'virement' | 'virement_instantane' | 'echeance_pret' | 'cotisation' | 'autre'
export type SourceCategorie = 'manuelle' | 'commercant' | 'type' | 'sirene'

export interface Operation {
  id: number
  statement_id: number | null
  account_id: number
  date: string
  value_date: string
  purchase_date: string | null
  counted_date: string
  section: string
  type: TypeOperation
  label: string
  details: string[]
  merchant: string | null
  amount: number
  direction: Sens
  merchant_id: number | null
  merchant_name: string | null
  merchant_ambiguous: boolean
  merchant_category?: CleCategorie | null
  category: CleCategorie | null
  category_source: SourceCategorie | null
}

export type ModePeriode = 'calendaire' | 'jour' | 'paie'
export interface Reglage { period: ModePeriode; start_day: number | null }

export interface Periode { id: string; start: string; end: string; label: string; current: boolean; complete: boolean }
export interface Periodes { periods: Periode[]; known_through: string | null }

export interface LigneResume { key: CleCategorie; name: string; amount: number; share_bp: number | null; operations: number }
export interface LigneAConfirmer { key: 'a_confirmer'; name: string; amount: number; share_bp: number | null; operations: number }
export interface MemeJour { date: string; total: number; difference: number; change_bp: number | null; categories: LigneResume[]; to_confirm: LigneAConfirmer }
export interface Reference { period: Periode; total: number; difference: number; change_bp: number | null; same_day?: MemeJour }
export interface Moyenne { periods: string[]; total: number; difference: number; change_bp: number | null }

export interface Resume {
  period: Periode | null
  known_through: string | null
  questions: number
  total: number
  previous: Reference | null
  average: Moyenne | null
  categories: LigneResume[]
  to_confirm: LigneAConfirmer
  income: number
  savings: number
}

export interface DetailCategorie {
  category: { key: CleCategorie | 'a_confirmer'; name: string; kind: Genre | null }
  period: Periode
  total: number
  operations: Operation[]
}

export interface PointHistorique extends Periode { total: number; categories: { key: CleCategorie; amount: number }[]; to_confirm: number; income: number; savings: number }
export interface Historique { periods: PointHistorique[]; known_through: string | null }

export type Cadence = 'monthly' | 'yearly'
export interface Abonnement { merchant_id: number | null; name: string; category: CleCategorie | null; category_name: string | null; cadence: Cadence; amount: number; occurrences: number; first: string; last: string; next: string; monthly: number }
export interface Abonnements { subscriptions: Abonnement[]; monthly_total: number; known_through: string | null }

export type RaisonQuestion = 'ambigu' | 'naf_ambigu' | 'introuvable' | 'sans_commercant' | (string & {})
export interface OperationQuestion { id: number; date: string; amount: number; direction: Sens; type: TypeOperation; label: string }
export interface Question { merchant_id: number | null; merchant_name: string | null; reason: RaisonQuestion; suggestion: CleCategorie | null; count: number; operations: OperationQuestion[] }
export interface Questions { questions: Question[]; total: number }

export type Portee = 'operation' | 'merchant'
export interface Classement { category: CleCategorie | null; scope: Portee }
export interface ResultatClassement { operation: Operation; before?: Operation; questions: number }
export interface Commercant { id: number; name: string; category: CleCategorie | null; ambiguous: boolean; suggestion: CleCategorie | null; naf: string | null; operations: number }

const periodeDe = (periode?: string) => (periode ? `?period=${encodeURIComponent(periode)}` : '')
const get = <T>(chemin: string) => requestAt<T>(TIRELIRE_URL, 'GET', chemin)
const envoyer = <T>(methode: string, chemin: string, corps?: unknown) => requestAt<T>(TIRELIRE_URL, methode, chemin, corps)

export const tirelireApi = {
  me: () => requestAt<TirelireMe>(TIRELIRE_URL, 'GET', '/me', undefined, { discret: true }),
  comptes: async () => (await get<{ accounts: Compte[] }>('/accounts')).accounts,
  releves: async () => (await get<{ statements: Releve[] }>('/statements')).statements,
  importer: (fichiers: File[]) => {
    const corps = new FormData()
    for (const f of fichiers) corps.append('file', f, f.name)
    return requestAt<ReponseImport>(TIRELIRE_URL, 'POST', '/statements/import', corps)
  },
  supprimer: (id: number) => requestAt<void>(TIRELIRE_URL, 'DELETE', `/statements/${id}`),
  chercher: async (q: string) => (await get<{ operations: Operation[] }>(`/operations?q=${encodeURIComponent(q)}`)).operations,
  operation: async (id: number) => (await get<{ operation: Operation }>(`/operations/${id}`)).operation,
  categories: async () => (await get<{ categories: Categorie[] }>('/categories')).categories,
  reglage: () => get<Reglage>('/settings'),
  changerReglage: (r: Reglage) => envoyer<Reglage>('PUT', '/settings', r),
  periodes: () => get<Periodes>('/periods'),
  resume: (periode?: string) => get<Resume>(`/summary${periodeDe(periode)}`),
  detail: (cle: CleCategorie | 'a_confirmer', periode?: string) => get<DetailCategorie>(`/summary/categories/${encodeURIComponent(cle)}${periodeDe(periode)}`),
  historique: () => get<Historique>('/history'),
  abonnements: () => get<Abonnements>('/subscriptions'),
  questions: () => get<Questions>('/questions'),
  repondre: (operation: number, c: Classement) => envoyer<ResultatClassement>('POST', `/questions/${operation}`, c),
  classer: (operation: number, c: Classement) => envoyer<ResultatClassement>('PUT', `/operations/${operation}/category`, c),
  banques: async () => (await get<{ banks: Banque[] }>('/bank/banks')).banks,
  liaisons: () => get<Liaisons>('/bank/links'),
  lier: (banque: string) => envoyer<{ url: string }>('POST', '/bank/links', { bank: banque }),
  synchroniser: (id: number) => envoyer<Synchro>('POST', `/bank/links/${id}/sync`),
  delier: (id: number) => requestAt<void>(TIRELIRE_URL, 'DELETE', `/bank/links/${id}`),
  reglerCommercant: (commercant: number, reglage: { ambiguous: boolean; category?: CleCategorie | null }) => envoyer<{ merchant: Commercant; questions: number }>('PATCH', `/merchants/${commercant}`, reglage),
}

export type ClientTirelire = typeof tirelireApi

export function messageErreur(e: unknown): string {
  if (e instanceof ApiError) {
    if (e.status === 401) return 'Ta session a expiré. Reconnecte-toi pour continuer.'
    if (e.code === 'bad_origin') return 'Cette adresse de l’app n’est pas autorisée par Tirelire.'
    if (e.code === 'too_soon') return 'Déjà mis à jour il y a moins d’un quart d’heure.'
    if (e.code === 'bank_rate_limited') return 'Ta banque limite le nombre de lectures par jour. Réessaie dans quelques heures.'
    if (e.code === 'link_inactive') return 'L’accès à ta banque a expiré. Reconnecte-la pour reprendre les mises à jour.'
    if (e.code === 'bank_unavailable') return 'La connexion bancaire n’est pas configurée sur le serveur.'
    if (e.code === 'bank_error') return 'Ta banque ou Enable Banking n’a pas répondu. Réessaie plus tard.'
    if (e.code === 'unknown_bank') return 'Cette banque n’est plus proposée.'
    if (e.status === 403) return 'Tu n’as pas accès à Tirelire.'
    if (e.status === 404) return 'Cet élément n’existe plus.'
    if (e.status === 413 || e.code === 'too_large') return 'Envoi trop volumineux : 8 Mo au plus par fichier, 32 Mo par envoi.'
    if (e.status === 400) return 'Tirelire n’a pas pu lire la demande.'
    if (e.code === 'timeout') return 'Tirelire ne répond pas. Réessaie dans un instant.'
    if (e.status >= 500) return 'Tirelire est indisponible pour le moment.'
    return e.message || 'Tirelire a refusé la demande.'
  }
  return 'Tirelire est injoignable. Vérifie ta connexion.'
}

export const introuvable = (e: unknown) => e instanceof ApiError && (e.status === 404 || e.status === 400)
