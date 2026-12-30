import { pluriel } from '@plbls/ui-svelte'
import { requestAt } from '../../lib/api'
import { avecPreuve } from '../../lib/preuve.svelte'

export interface Base { name: string; owner: string; size: number | null }
export interface Serveur { name: string; base: string; databases: Base[]; error: string | null }
export interface ResumeTable { name: string; kind: string; rows: number; size: number }
export interface Schema { name: string; tables: ResumeTable[] }
export interface Colonne { name: string; type: string; required: boolean; default: string | null; computed: boolean; automatic: boolean }
export interface Table { kind: string; columns: Colonne[]; key: string[]; indexes: Definition[]; constraints: Definition[] }
export interface Definition { name: string; definition: string }
export type Valeur = string | null
export interface Page { rows: Valeur[][]; more: boolean; page_size: number }
export interface Resultat { columns: string[]; rows: Valeur[][]; more: boolean; affected: number }
export interface Lieu { serveur: string; base: string; schema: string; table: string }
export interface SaisieColonne { nom: string; type: string; obligatoire: boolean; defaut: string; cle: boolean }

export interface Copie { source: string; size: number; made_at: string }
export interface BaseEssayee { name: string; state: 'ok' | 'empty' | 'missing' | 'unreadable'; tables: number | null; rows: number | null; live_tables: number | null }
export interface Essai { source: string; copy_made_at: string; started_at: string; finished_at: string | null; step: string; error: string | null; databases: BaseEssayee[]; cleaned: boolean }

const chemin = (...parties: string[]) => ['/api/postgres', ...parties.map(encodeURIComponent)].join('/')
const lire = <T>(url: string) => requestAt<T>('', 'GET', url)

export const pg = {
  serveurs: () => lire<Serveur[]>(chemin()),
  schemas: (serveur: string, base: string) => lire<Schema[]>(chemin(serveur, base)),
  table: (l: Lieu) => lire<Table>(chemin(l.serveur, l.base, l.schema, l.table)),
  lignes: (l: Lieu, f: Record<string, string>) => lire<Page>(`${chemin(l.serveur, l.base, l.schema, l.table)}/lignes?${new URLSearchParams(f)}`),
  essai: (serveur: string) => lire<{ copies: Copie[]; last: Essai | null }>(`/api/essais/${encodeURIComponent(serveur)}`),
  essayer: (serveur: string, source: string) => avecPreuve(() => requestAt('', 'POST', `/api/essais/${encodeURIComponent(serveur)}`, { source })),
  executer: (serveur: string, base: string, sql: string, write = true) => avecPreuve(() => requestAt<Resultat[]>('', 'POST', chemin(serveur, base), { sql, write })),
}

export const GENRES: Record<string, string> = { v: 'vue', m: 'vue matérialisée', f: 'table externe', p: 'table partitionnée' }
export const TYPES = ['text', 'integer', 'bigint', 'bigint GENERATED ALWAYS AS IDENTITY', 'boolean', 'numeric(12,2)', 'double precision', 'date', 'timestamptz', 'uuid', 'jsonb', 'bytea']
export const estTable = (kind: string) => kind === 'r' || kind === 'p'

export const id = (nom: string) => `"${nom.replaceAll('"', '""')}"`
export const valeur = (v: Valeur) => (v === null ? 'NULL' : `${v.includes('\\') ? 'E' : ''}'${v.replaceAll('\\', '\\\\').replaceAll("'", "''")}'`)
const ou = (l: { schema: string; table: string }) => `${id(l.schema)}.${id(l.table)}`
const choix = (cle: Record<string, string>) => Object.entries(cle).map(([k, v]) => `${id(k)} = ${valeur(v)}`).join(' AND ')

export const cleDe = (t: Table, ligne: Valeur[]) => Object.fromEntries(t.key.map((k) => [k, ligne[t.columns.findIndex((c) => c.name === k)] ?? '']))

export const colonneVide = (): SaisieColonne => ({ nom: '', type: 'text', obligatoire: false, defaut: '', cle: false })
export const saisieDe = (c: Colonne): SaisieColonne => ({ nom: c.name, type: c.type, obligatoire: c.required, defaut: c.computed ? '' : (c.default ?? ''), cle: false })

const definir = (c: SaisieColonne) => `${id(c.nom.trim())} ${c.type.trim()}${c.defaut.trim() ? ` DEFAULT ${c.defaut.trim()}` : ''}${c.obligatoire ? ' NOT NULL' : ''}`

export const ordres = {
  creerBase: (nom: string) => `CREATE DATABASE ${id(nom)}`,
  renommerBase: (nom: string, nouveau: string) => `ALTER DATABASE ${id(nom)} RENAME TO ${id(nouveau)}`,
  supprimerBase: (nom: string) => `DROP DATABASE ${id(nom)}`,
  creerSchema: (nom: string) => `CREATE SCHEMA ${id(nom)}`,
  renommerSchema: (nom: string, nouveau: string) => `ALTER SCHEMA ${id(nom)} RENAME TO ${id(nouveau)}`,
  supprimerSchema: (nom: string) => `DROP SCHEMA ${id(nom)} CASCADE`,
  creerTable: (schema: string, table: string, colonnes: SaisieColonne[]) => {
    const cles = colonnes.filter((c) => c.cle).map((c) => id(c.nom.trim()))
    return `CREATE TABLE ${ou({ schema, table })} (${[...colonnes.map(definir), ...(cles.length ? [`PRIMARY KEY (${cles.join(', ')})`] : [])].join(', ')})`
  },
  renommerTable: (l: Lieu, nouveau: string) => `ALTER TABLE ${ou(l)} RENAME TO ${id(nouveau)}`,
  viderTable: (l: Lieu) => `TRUNCATE ${ou(l)}`,
  supprimerTable: (l: Lieu, kind: string) => `DROP ${kind === 'v' ? 'VIEW' : kind === 'm' ? 'MATERIALIZED VIEW' : kind === 'f' ? 'FOREIGN TABLE' : 'TABLE'} ${ou(l)}`,
  ajouterColonne: (l: Lieu, c: SaisieColonne) => `ALTER TABLE ${ou(l)} ADD COLUMN ${definir(c)}`,
  modifierColonne: (l: Lieu, avant: Colonne, c: SaisieColonne) => {
    const a = saisieDe(avant)
    const [col, defaut, type] = [id(avant.name), c.defaut.trim(), c.type.trim()]
    const nouveauType = type !== a.type
    const change = [
      ...(nouveauType && a.defaut ? [`ALTER COLUMN ${col} DROP DEFAULT`] : []),
      ...(nouveauType ? [`ALTER COLUMN ${col} TYPE ${type} USING ${col}::${type}`] : []),
      ...(defaut !== a.defaut || (nouveauType && defaut) ? [`ALTER COLUMN ${col} ${defaut ? `SET DEFAULT ${defaut}` : 'DROP DEFAULT'}`] : []),
      ...(c.obligatoire !== a.obligatoire ? [`ALTER COLUMN ${col} ${c.obligatoire ? 'SET' : 'DROP'} NOT NULL`] : []),
    ]
    return [
      ...(change.length ? [`ALTER TABLE ${ou(l)} ${change.join(', ')}`] : []),
      ...(c.nom.trim() !== avant.name ? [`ALTER TABLE ${ou(l)} RENAME COLUMN ${col} TO ${id(c.nom.trim())}`] : []),
    ].join('; ')
  },
  supprimerColonne: (l: Lieu, nom: string) => `ALTER TABLE ${ou(l)} DROP COLUMN ${id(nom)}`,
  ajouterLigne: (l: Lieu, valeurs: Record<string, Valeur>) => {
    const noms = Object.keys(valeurs)
    return `INSERT INTO ${ou(l)} ${noms.length ? `(${noms.map(id).join(', ')}) VALUES (${noms.map((n) => valeur(valeurs[n])).join(', ')})` : 'DEFAULT VALUES'}`
  },
  modifierLigne: (l: Lieu, cle: Record<string, string>, valeurs: Record<string, Valeur>) => `UPDATE ${ou(l)} SET ${Object.entries(valeurs).map(([n, v]) => `${id(n)} = ${valeur(v)}`).join(', ')} WHERE ${choix(cle)}`,
  supprimerLigne: (l: Lieu, cle: Record<string, string>) => `DELETE FROM ${ou(l)} WHERE ${choix(cle)}`,
}

export const ETAPES: Record<string, string> = { preparation: 'Création d’une base temporaire.', restauration: 'Restauration de la copie.', verification: 'Lecture des bases restaurées.', menage: 'Suppression de la base temporaire.' }
export const VERDICTS: Record<BaseEssayee['state'], string> = { ok: 'Restaurée', empty: 'Vide', missing: 'Absente de la copie', unreadable: 'Illisible' }

export function bilan(e: Essai): { ok: boolean; titre: string; texte: string } {
  const rates = e.databases.filter((b) => b.state !== 'ok')
  const restaurees = e.databases.filter((b) => b.state === 'ok')
  const somme = (k: 'tables' | 'rows') => restaurees.reduce((n, b) => n + (b[k] ?? 0), 0)
  if (!e.databases.length) return { ok: false, titre: 'L’essai n’a pas abouti', texte: e.error ?? 'Aucune base dans la copie.' }
  if (e.error || rates.length) return { ok: false, titre: 'Cette copie n’est pas complète', texte: [rates.map((b) => `${b.name} : ${VERDICTS[b.state].toLowerCase()}`).join('\n'), e.error].filter(Boolean).join('\n') }
  return { ok: true, titre: 'Cette copie se restaure bien', texte: `${pluriel(restaurees.length, 'base')}, ${pluriel(somme('tables'), 'table')}, ${pluriel(somme('rows'), 'ligne')}.` }
}
