import { ApiError, fichierAt, requestAt } from '../../lib/api'
import type { Cible } from '../../components/Partager.svelte'
import { config } from '../../lib/config'

export const GRIFFON_URL = config.griffonUrl
export const griffonOn = () => !!GRIFFON_URL

export type Role = 'owner' | 'write' | 'read'

export interface GriffonMe { sub: string; name: string; email: string; permissions: { access: boolean } }

export interface Note {
  id: string
  folder_id: string | null
  title: string
  content: string
  tags: string[]
  links: string[]
  version: number
  revision: number
  updated_by: string
  created_at: string
  updated_at: string
  deleted_at: string | null
  role: Role
}

export interface Dossier {
  id: string
  parent_id: string | null
  name: string
  revision: number
  created_at: string
  updated_at: string
  deleted_at: string | null
  role: Role
}

export interface Synchro { cursor: number; folders: Dossier[]; notes: Note[]; visible: { folders: string[]; notes: string[] } }
export interface Conflit { note: Note; copy?: Note }
export interface Resultat { id: string; folder_id: string | null; title: string; snippet: string; tags: string[]; updated_at: string }
export interface Fichier { id: string; note_id: string; name: string; type: string; size: number; created_at: string }
export type Genre = 'note' | 'folder'
export interface PartageDonne { id: string; kind: Genre; target_id: string; account?: string | null; name?: string; email: string; role: 'read' | 'write'; created_at: string }
export interface PartageRecu { id: string; kind: Genre; target_id: string; owner?: string; owner_name: string; role: 'read' | 'write'; created_at: string }
export interface Partages { given: PartageDonne[]; received: PartageRecu[] }

export interface EcritureNote { title: string; content: string; folder_id: string | null; version: number; device?: string; merge?: boolean }

export const FICHIER_MAX = 10 * 1024 * 1024
export const TYPES_FICHIER = ['image/png', 'image/jpeg', 'image/gif', 'image/webp', 'application/pdf']

const enc = encodeURIComponent
const appel = <T>(methode: string, chemin: string, corps?: unknown) => requestAt<T>(GRIFFON_URL, methode, chemin, corps)

export const griffonApi = {
  me: () => requestAt<GriffonMe>(GRIFFON_URL, 'GET', '/me', undefined, { discret: true }),
  synchroniser: (depuis: number) => appel<Synchro>('GET', `/sync?since=${depuis}`),
  creerNote: (n: { id: string; folder_id: string | null; title: string; content: string }) => appel<Note>('POST', '/notes', n),
  lireNote: (id: string) => appel<Note>('GET', `/notes/${enc(id)}`),
  ecrireNote: (id: string, e: EcritureNote) => appel<Note>('PUT', `/notes/${enc(id)}`, e),
  supprimerNote: (id: string) => appel<void>('DELETE', `/notes/${enc(id)}`),
  restaurerNote: (id: string) => appel<Note>('POST', `/notes/${enc(id)}/restore`),
  creerDossier: (d: { id: string; parent_id: string | null; name: string }) => appel<Dossier>('POST', '/folders', d),
  modifierDossier: (id: string, m: { name?: string; parent_id?: string | null }) => appel<Dossier>('PATCH', `/folders/${enc(id)}`, m),
  supprimerDossier: (id: string) => appel<void>('DELETE', `/folders/${enc(id)}`),
  restaurerDossier: (id: string) => appel<Dossier>('POST', `/folders/${enc(id)}/restore`),
  viderCorbeille: () => appel<void>('DELETE', '/trash'),
  chercher: (q: string, tag?: string) => appel<{ results: Resultat[] }>('GET', `/search?q=${enc(q)}${tag ? `&tag=${enc(tag)}` : ''}`),
  partages: () => appel<Partages>('GET', '/shares'),
  partager: (p: { kind: Genre; target_id: string; role: 'read' | 'write' } & Cible) => appel<PartageDonne>('POST', '/shares', p),
  retirerPartage: (id: string) => appel<void>('DELETE', `/shares/${enc(id)}`),
  joindre: (note: string, fichier: Blob, nom: string) => appel<Fichier>('POST', `/notes/${enc(note)}/files?name=${enc(nom)}`, fichier),
  fichier: async (id: string) => (await fichierAt(GRIFFON_URL, `/files/${enc(id)}`, 'fichier')).blob,
}

export type ClientGriffon = typeof griffonApi

export const conflit = (e: unknown): Conflit | null => {
  if (!(e instanceof ApiError) || e.status !== 409 || e.code !== 'conflict') return null
  const d = e.data as Partial<Conflit>
  return d.note ? { note: d.note, copy: d.copy } : null
}

export const horsLigne = (e: unknown) => !(e instanceof ApiError) || e.status === 0 || e.status >= 500 || e.status === 429 || e.status === 408

export const message = (e: unknown, defaut = 'Griffon ne répond pas.') => (e instanceof ApiError && e.message ? e.message : defaut)
