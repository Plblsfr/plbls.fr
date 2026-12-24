import type { PhotosRecues } from '../../../../web/estompe/src/lib/platform'
import { nativeSession, type SessionCall } from './bridge'

const octetsDe = (b64: string) => Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))

async function lire(session: SessionCall): Promise<PhotosRecues | null> {
  const lot = await session({ op: 'recues' })
  let refusees = lot.refusees ?? 0
  const fichiers: File[] = []
  for (const [numero, p] of (lot.photos ?? []).entries()) {
    const morceaux: Uint8Array<ArrayBuffer>[] = []
    let position = 0
    while (position < p.taille) {
      const { donnees } = await session({ op: 'recueLire', numero, position })
      if (!donnees) break
      const m = octetsDe(donnees)
      morceaux.push(m)
      position += m.length
    }
    if (p.taille && position === p.taille) fichiers.push(new File(morceaux, p.nom, { type: p.type }))
    else refusees++
  }
  return fichiers.length || refusees ? { ouvrir: !!lot.ouvrir, fichiers, refusees } : null
}

export function photosRecues(recevoir: (photos: PhotosRecues) => void): () => void {
  const page = window as unknown as { __estompeRecues?: () => void }
  let actif = true
  let file = Promise.resolve()
  const relever = () => {
    file = file.then(async () => {
      const session = nativeSession()
      const lot = actif && session ? await lire(session) : null
      if (lot && actif) recevoir(lot)
    }).catch(() => {})
  }
  page.__estompeRecues = relever
  relever()
  return () => { actif = false; delete page.__estompeRecues }
}
