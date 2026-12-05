export interface EtatFichier { recu: number; taille: number | null; enCours: boolean; erreur: string | null }

export interface Stockage {
  demarrer(cle: string, url: string, taille: number): void
  arreter(cle: string): void
  etat(cle: string): Promise<EtatFichier | null>
  retirer(cle: string): Promise<void>
  source(cle: string): Promise<string | null>
  ecrire(cle: string, b: Blob): Promise<void>
  lire(cle: string): Promise<Blob | null>
  libre(): Promise<number | null>
  conserver(): Promise<void>
}

export interface Ecriture { write(b: BufferSource | Blob): Promise<void>; seek(n: number): Promise<void>; truncate(n: number): Promise<void>; close(): Promise<void> }
export interface FichierOpfs { getFile(): Promise<Blob>; createWritable(o?: { keepExistingData?: boolean }): Promise<Ecriture> }
export interface DossierOpfs {
  getDirectoryHandle(name: string, o?: { create?: boolean }): Promise<DossierOpfs>
  getFileHandle(name: string, o?: { create?: boolean }): Promise<FichierOpfs>
  removeEntry(name: string): Promise<void>
}

export const RACINE = 'entracte-hors-ligne'
export const PALIER_ECRITURE = 32 * 1024 ** 2
export type Telecharge = (url: string, depuis: number, signal: AbortSignal) => Promise<Response>

const telechargerPlage: Telecharge = (url, depuis, signal) => fetch(url, { signal, headers: depuis > 0 ? { Range: `bytes=${depuis}-` } : {} })

export class ErreurHttp extends Error {
  constructor(public status: number) { super(`HTTP ${status}`) }
}

interface Tache { stop: AbortController; recu: number; taille: number; erreur: string | null; fin: Promise<void> }

export function stockageOpfs(racine: () => Promise<DossierOpfs | null>, telecharger: Telecharge = telechargerPlage, palierEcriture = PALIER_ECRITURE): Stockage {
  const taches = new Map<string, Tache>()
  const erreurs = new Map<string, string>()
  let dossier: Promise<DossierOpfs | null> | null = null
  const ouvrir = () => (dossier ??= racine().then((r) => r?.getDirectoryHandle(RACINE, { create: true }) ?? null).catch(() => null))
  const fichier = async (cle: string, create = false) => {
    const d = await ouvrir()
    if (!d) return null
    try { return await d.getFileHandle(cle, { create }) } catch { return null }
  }
  const tailleDe = async (cle: string) => (await (await fichier(cle))?.getFile().catch(() => null))?.size ?? 0

  async function copier(cle: string, url: string, t: Tache) {
    const f = await fichier(cle, true)
    if (!f) throw new Error('stockage indisponible sur cet appareil')
    let deja = (await f.getFile()).size
    if (deja >= t.taille && t.taille > 0) { t.recu = deja; return }
    const r = await telecharger(url, deja, t.stop.signal)
    if (r.status === 200) deja = 0
    else if (r.status !== 206) throw new ErreurHttp(r.status)
    if (!r.body) throw new Error('réponse vide')
    t.recu = deja
    let w = await f.createWritable({ keepExistingData: true })
    await w.truncate(deja)
    await w.seek(deja)
    let palier = 0
    const lecteur = r.body.getReader()
    try {
      for (;;) {
        const { done, value } = await lecteur.read()
        if (done) break
        await w.write(value)
        t.recu += value.byteLength
        palier += value.byteLength
        if (palier >= palierEcriture) {
          palier = 0
          await w.close()
          w = await f.createWritable({ keepExistingData: true })
          await w.seek(t.recu)
        }
      }
    } finally {
      await w.close().catch(() => {})
    }
  }

  return {
    demarrer(cle, url, taille) {
      if (taches.has(cle)) return
      erreurs.delete(cle)
      const t: Tache = { stop: new AbortController(), recu: 0, taille, erreur: null, fin: Promise.resolve() }
      t.fin = copier(cle, url, t).catch((e: unknown) => {
        if (!t.stop.signal.aborted) erreurs.set(cle, e instanceof ErreurHttp ? `HTTP ${e.status}` : e instanceof Error ? e.message : String(e))
      }).finally(() => { if (taches.get(cle) === t) taches.delete(cle) })
      taches.set(cle, t)
    },
    arreter(cle) {
      taches.get(cle)?.stop.abort()
      taches.delete(cle)
    },
    async etat(cle) {
      const t = taches.get(cle)
      if (t) return { recu: t.recu, taille: t.taille, enCours: true, erreur: null }
      const f = await fichier(cle)
      if (!f) return null
      return { recu: await tailleDe(cle), taille: null, enCours: false, erreur: erreurs.get(cle) ?? null }
    },
    async retirer(cle) {
      const t = taches.get(cle)
      if (t) { t.stop.abort(); taches.delete(cle); await t.fin }
      erreurs.delete(cle)
      await (await ouvrir())?.removeEntry(cle).catch(() => {})
    },
    async source(cle) {
      const f = await (await fichier(cle))?.getFile().catch(() => null)
      return f ? URL.createObjectURL(f) : null
    },
    async ecrire(cle, b) {
      const f = await fichier(cle, true)
      if (!f) return
      const w = await f.createWritable()
      await w.write(b)
      await w.close()
    },
    async lire(cle) {
      return (await (await fichier(cle))?.getFile().catch(() => null)) ?? null
    },
    async libre() {
      try {
        const e = await navigator.storage?.estimate?.()
        return e?.quota != null ? Math.max(0, e.quota - (e.usage ?? 0)) : null
      } catch { return null }
    },
    async conserver() {
      try { await navigator.storage?.persist?.() } catch { return }
    },
  }
}

export async function racineNavigateur(): Promise<DossierOpfs | null> {
  try {
    const s = navigator.storage as { getDirectory?: () => Promise<unknown> } | undefined
    return s?.getDirectory ? ((await s.getDirectory()) as DossierOpfs) : null
  } catch { return null }
}
