import type { Voyage, VoyagePartage } from './api'

export type VoyageGarde = (Voyage | VoyagePartage) & { garde_at: string }
export interface EntreeIndex { id: string; titre: string; garde_at: string; partage?: boolean; message?: string; de?: { id: string; pseudo: string } }
export interface Index { compte: string; voyages: EntreeIndex[] }

export const CLE_INDEX = 'estompe-voyages-index'
const BASE = 'estompe-voyages'
const MAGASIN = 'voyages'

export interface Depot {
  lire(id: string): Promise<VoyageGarde | null>
  enregistrer(v: VoyageGarde): Promise<void>
  supprimer(id: string): Promise<void>
  tous(): Promise<VoyageGarde[]>
  effacer(): Promise<void>
}

export function depotMemoire(): Depot & { voyages: Map<string, VoyageGarde> } {
  const voyages = new Map<string, VoyageGarde>()
  return {
    voyages,
    lire: async (id) => (voyages.has(id) ? structuredClone(voyages.get(id)!) : null),
    enregistrer: async (v) => { voyages.set(v.id, structuredClone(v)) },
    supprimer: async (id) => { voyages.delete(id) },
    tous: async () => [...voyages.values()].map((v) => structuredClone(v)),
    effacer: async () => { voyages.clear() },
  }
}

function ouvrir(nom: string): Promise<IDBDatabase> {
  return new Promise((ok, ko) => {
    const r = indexedDB.open(nom, 1)
    r.onupgradeneeded = () => { if (!r.result.objectStoreNames.contains(MAGASIN)) r.result.createObjectStore(MAGASIN) }
    r.onsuccess = () => ok(r.result)
    r.onerror = () => ko(r.error)
  })
}

function requete<T>(db: IDBDatabase, mode: IDBTransactionMode, faire: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  return new Promise((ok, ko) => {
    const t = db.transaction(MAGASIN, mode)
    const r = faire(t.objectStore(MAGASIN))
    t.oncomplete = () => ok(r.result)
    t.onerror = () => ko(t.error)
    t.onabort = () => ko(t.error)
  })
}

export function depotIndexe(compte: string): Depot {
  const nom = `${BASE}-${compte}`
  let db: Promise<IDBDatabase> | null = null
  const base = () => (db ??= ouvrir(nom))
  const sur = async <T>(mode: IDBTransactionMode, faire: (s: IDBObjectStore) => IDBRequest<T>, defaut: T): Promise<T> => {
    try { return await requete(await base(), mode, faire) } catch { return defaut }
  }
  return {
    lire: async (id) => (await sur<VoyageGarde | undefined>('readonly', (s) => s.get(id), undefined)) ?? null,
    enregistrer: async (v) => { await sur('readwrite', (s) => s.put(JSON.parse(JSON.stringify(v)), v.id) as IDBRequest<IDBValidKey | undefined>, undefined) },
    supprimer: async (id) => { await sur('readwrite', (s) => s.delete(id), undefined) },
    tous: async () => sur<VoyageGarde[]>('readonly', (s) => s.getAll() as IDBRequest<VoyageGarde[]>, []),
    effacer: async () => {
      try { (await base()).close() } catch { }
      db = null
      await new Promise<void>((ok) => { const r = indexedDB.deleteDatabase(nom); r.onsuccess = r.onerror = r.onblocked = () => ok() })
    },
  }
}

export const depotPour = (compte: string): Depot => (typeof indexedDB === 'undefined' ? depotMemoire() : depotIndexe(compte))

export function lireIndex(stockage: Pick<Storage, 'getItem'> | undefined = typeof localStorage === 'undefined' ? undefined : localStorage): Index | null {
  try {
    const brut = stockage?.getItem(CLE_INDEX)
    if (!brut) return null
    const i = JSON.parse(brut) as Index
    return typeof i?.compte === 'string' && Array.isArray(i.voyages) ? i : null
  } catch { return null }
}

export function ecrireIndex(i: Index | null, stockage: Pick<Storage, 'setItem' | 'removeItem'> | undefined = typeof localStorage === 'undefined' ? undefined : localStorage) {
  try {
    if (!i?.voyages.length) stockage?.removeItem(CLE_INDEX)
    else stockage?.setItem(CLE_INDEX, JSON.stringify(i))
  } catch { }
}

export function indexAvec(i: Index | null, compte: string, v: EntreeIndex): Index {
  const base = i && i.compte === compte ? i.voyages.filter((x) => x.id !== v.id) : []
  return { compte, voyages: [v, ...base].slice(0, 50) }
}

export const indexSans = (i: Index | null, id: string): Index | null => (i ? { ...i, voyages: i.voyages.filter((x) => x.id !== id) } : null)

export const feuillesHorsLigne = (): EntreeIndex[] => lireIndex()?.voyages ?? []
