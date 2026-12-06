import type { EnregistrementDriver, OptionsEnregistrement } from '../../src/lib/platform'
import { navigateurSimple } from '../../src/lib/enregistrement'

export interface Ecrivain { write(d: Uint8Array | Blob): Promise<void>; close(): Promise<void>; abort(): Promise<void> }
export type Selecteur = (o: { suggestedName: string }) => Promise<{ createWritable(): Promise<Ecrivain> }>
type Chercher = (url: string, init: RequestInit) => Promise<Response>

export const EN_MEMOIRE_MAX = 512 * 1024 ** 2

export async function copier(reponse: Response, ecrire: (morceau: Uint8Array) => Promise<void>, o: Pick<OptionsEnregistrement, 'progression'>, taille: number | null) {
  const total = Number(reponse.headers.get('content-length')) || taille
  let recu = 0
  o.progression(0, total)
  const lecteur = reponse.body!.getReader()
  for (;;) {
    const { done, value } = await lecteur.read()
    if (done) return
    await ecrire(value)
    recu += value.byteLength
    o.progression(recu, total)
  }
}

async function obtenir(chercher: Chercher, url: string, signal: AbortSignal) {
  const r = await chercher(url, { credentials: 'include', signal })
  if (!r.ok || !r.body) throw new Error(`HTTP ${r.status}`)
  return r
}

export function enregistrementNavigateur(selecteur: Selecteur | undefined, chercher: Chercher = (u, i) => fetch(u, i)): EnregistrementDriver {
  return {
    telephone: false,
    selecteur: !!selecteur,
    async enregistrer(s, o) {
      if (o.demander && selecteur) {
        let fichier: Awaited<ReturnType<Selecteur>>
        try {
          fichier = await selecteur({ suggestedName: s.nom })
        } catch (e) {
          if (e instanceof DOMException && e.name === 'AbortError') return 'annule'
          throw e
        }
        const ecrivain = await fichier.createWritable()
        try {
          if ('blob' in s) {
            o.progression(0, s.blob.size)
            await ecrivain.write(s.blob)
            o.progression(s.blob.size, s.blob.size)
          } else await copier(await obtenir(chercher, s.url, o.signal), (m) => ecrivain.write(m), o, s.taille)
          await ecrivain.close()
          return 'termine'
        } catch (e) {
          await ecrivain.abort().catch(() => {})
          if (e instanceof TypeError && 'url' in s && !o.signal.aborted) return navigateurSimple.enregistrer(s, o)
          throw e
        }
      }
      if ('url' in s && s.taille != null && s.taille <= EN_MEMOIRE_MAX) {
        try {
          const morceaux: Uint8Array[] = []
          await copier(await obtenir(chercher, s.url, o.signal), async (m) => { morceaux.push(m) }, o, s.taille)
          await navigateurSimple.enregistrer({ blob: new Blob(morceaux as BlobPart[]), nom: s.nom }, o)
          return 'termine'
        } catch (e) {
          if (o.signal.aborted) throw e
        }
      }
      return navigateurSimple.enregistrer(s, o)
    },
  }
}

export const enregistrement = enregistrementNavigateur(typeof window !== 'undefined' && 'showSaveFilePicker' in window ? (window as unknown as { showSaveFilePicker: Selecteur }).showSaveFilePicker.bind(window) : undefined)
