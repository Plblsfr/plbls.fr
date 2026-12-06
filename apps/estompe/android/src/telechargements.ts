import { nativeBridge } from './bridge'

export interface PontTelechargement { telechargerFichier(url: string, nom: string): string }

export function telechargerAndroid(pont: () => PontTelechargement | undefined) {
  return async (url: string, nom: string): Promise<string | null> => {
    const p = pont()
    if (!p) return 'Cette version de l’app ne sait pas encore télécharger de fichier : mets-la à jour.'
    return p.telechargerFichier(url, nom) || null
  }
}

export const telecharger = telechargerAndroid(() => { const b = nativeBridge(); return b?.telechargerFichier ? (b as PontTelechargement) : undefined })
