import type { Dossier, Note } from './api'
import type { Base, Operation } from './file'

export type Refus = { raison: string; base?: Base }

export interface RefusFichier { note: string; nom: string; type: string; raison: string; reessayer: boolean }

export interface Etat { curseur: number; notes: Note[]; dossiers: Dossier[]; file: Operation[]; refus?: Record<string, Refus>; refusFichiers?: Record<string, RefusFichier> }

export interface Depot {
  charger(): Promise<Etat | null>
  enregistrer(e: Etat): Promise<void>
  image(id: string): Promise<Blob | null>
  garderImage(id: string, b: Blob): Promise<void>
  oublierImage(id: string): Promise<void>
  effacer(): Promise<void>
}

export function depotMemoire(depart: Etat | null = null): Depot & { etat: Etat | null; images: Map<string, Blob> } {
  const images = new Map<string, Blob>()
  const d = {
    etat: depart,
    images,
    charger: async () => (d.etat ? structuredClone(d.etat) : null),
    enregistrer: async (e: Etat) => { d.etat = structuredClone(e) },
    image: async (id: string) => images.get(id) ?? null,
    garderImage: async (id: string, b: Blob) => { images.set(id, b) },
    oublierImage: async (id: string) => { images.delete(id) },
    effacer: async () => { d.etat = null; images.clear() },
  }
  return d
}

const BASE = 'griffon'
const MAGASINS = ['etat', 'images'] as const

function ouvrir(nom: string): Promise<IDBDatabase> {
  return new Promise((ok, ko) => {
    const r = indexedDB.open(nom, 1)
    r.onupgradeneeded = () => { for (const m of MAGASINS) if (!r.result.objectStoreNames.contains(m)) r.result.createObjectStore(m) }
    r.onsuccess = () => ok(r.result)
    r.onerror = () => ko(r.error)
  })
}

function requete<T>(db: IDBDatabase, magasin: string, mode: IDBTransactionMode, faire: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  return new Promise((ok, ko) => {
    const t = db.transaction(magasin, mode)
    const r = faire(t.objectStore(magasin))
    t.oncomplete = () => ok(r.result)
    t.onerror = () => ko(t.error)
    t.onabort = () => ko(t.error)
  })
}

export function depotIndexe(sub: string): Depot {
  const nom = `${BASE}-${sub}`
  let db: Promise<IDBDatabase> | null = null
  const base = () => (db ??= ouvrir(nom))
  const sur = async <T>(magasin: string, mode: IDBTransactionMode, faire: (s: IDBObjectStore) => IDBRequest<T>, defaut: T): Promise<T> => {
    try { return await requete(await base(), magasin, mode, faire) } catch { return defaut }
  }
  return {
    charger: async () => (await sur<Etat | undefined>('etat', 'readonly', (s) => s.get('etat'), undefined)) ?? null,
    enregistrer: async (e) => { await sur('etat', 'readwrite', (s) => s.put(JSON.parse(JSON.stringify(e)), 'etat') as IDBRequest<IDBValidKey | undefined>, undefined) },
    image: async (id) => (await sur<Blob | undefined>('images', 'readonly', (s) => s.get(id), undefined)) ?? null,
    garderImage: async (id, b) => { await sur('images', 'readwrite', (s) => s.put(b, id) as IDBRequest<IDBValidKey | undefined>, undefined) },
    oublierImage: async (id) => { await sur('images', 'readwrite', (s) => s.delete(id), undefined) },
    effacer: async () => {
      try { (await base()).close() } catch { }
      db = null
      await new Promise<void>((ok) => { const r = indexedDB.deleteDatabase(nom); r.onsuccess = r.onerror = r.onblocked = () => ok() })
    },
  }
}

export const depotPour = (sub: string): Depot => (typeof indexedDB === 'undefined' ? depotMemoire() : depotIndexe(sub))
