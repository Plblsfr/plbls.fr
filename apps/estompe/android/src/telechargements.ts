import type { EnregistrementDriver } from '../../../../web/estompe/src/lib/platform'
import { RefusEnregistrement } from '../../../../web/estompe/src/lib/enregistrement'
import { nativeBridge } from './bridge'

export interface PontTelechargement {
  telechargementDemarrer(json: string): string
  telechargementAnnuler(id: string): void
  telechargementChoisirDossier(id: string): void
}

export interface EvenementTelechargement {
  id: string
  etat: 'progression' | 'termine' | 'annule' | 'erreur' | 'dossier'
  recu?: number
  total?: number | null
  message?: string
  dossier?: string
}

const A_METTRE_A_JOUR = 'Cette version de l’app ne sait pas encore enregistrer de fichier : mets-la à jour.'

export function libelleDossier(dossier: string | null): string {
  if (!dossier) return 'Téléchargements'
  const document = decodeURIComponent(dossier.split('/tree/')[1] ?? dossier)
  const [volume, chemin = ''] = document.split(':')
  return volume === 'primary' ? chemin || 'Stockage interne' : `${volume}/${chemin}`
}

async function base64(blob: Blob): Promise<string> {
  const octets = new Uint8Array(await blob.arrayBuffer())
  let texte = ''
  for (let i = 0; i < octets.length; i += 0x8000) texte += String.fromCharCode(...octets.subarray(i, i + 0x8000))
  return btoa(texte)
}

export function enregistrementAndroid(pont: () => PontTelechargement | undefined, cible: object = window): EnregistrementDriver {
  const attentes = new Map<string, (e: EvenementTelechargement) => void>()
  ;(cible as { __estompeTelechargement?: (json: string) => void }).__estompeTelechargement = (json) => {
    const e = JSON.parse(json) as EvenementTelechargement
    attentes.get(e.id)?.(e)
  }
  let suivant = 0
  const nouvelId = () => `a${Date.now().toString(36)}-${++suivant}`
  const exiger = () => {
    const p = pont()
    if (!p) throw new RefusEnregistrement(A_METTRE_A_JOUR)
    return p
  }

  return {
    telephone: true,
    selecteur: true,
    dossier: {
      async choisir() {
        const p = exiger()
        const id = nouvelId()
        return new Promise<string | null>((resolve, reject) => {
          attentes.set(id, (e) => {
            attentes.delete(id)
            if (e.etat === 'erreur') reject(new RefusEnregistrement(e.message || 'Dossier inaccessible.'))
            else resolve(e.etat === 'dossier' ? e.dossier ?? null : null)
          })
          p.telechargementChoisirDossier(id)
        })
      },
      libelle: libelleDossier,
    },
    async enregistrer(s, o) {
      const p = exiger()
      const id = nouvelId()
      const donnees = 'blob' in s ? await base64(s.blob) : ''
      return new Promise((resolve, reject) => {
        const annuler = () => p.telechargementAnnuler(id)
        const fin = () => {
          attentes.delete(id)
          o.signal.removeEventListener('abort', annuler)
        }
        attentes.set(id, (e) => {
          if (e.etat === 'progression') return o.progression(e.recu ?? 0, e.total ?? null)
          fin()
          if (e.etat === 'termine') resolve('termine')
          else if (e.etat === 'annule') resolve('annule')
          else reject(new RefusEnregistrement(e.message || `${s.nom} n’a pas pu être enregistré.`))
        })
        o.signal.addEventListener('abort', annuler, { once: true })
        const refus = p.telechargementDemarrer(JSON.stringify({ id, nom: s.nom, url: 'url' in s ? s.url : '', donnees, mime: 'blob' in s ? s.blob.type : '', demander: o.demander, dossier: o.dossier ?? '' }))
        if (refus) {
          fin()
          reject(new RefusEnregistrement(refus))
        }
      })
    },
  }
}

export const enregistrement = enregistrementAndroid(() => { const b = nativeBridge(); return b?.telechargementDemarrer ? (b as PontTelechargement) : undefined })
