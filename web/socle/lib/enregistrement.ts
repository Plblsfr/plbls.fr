import type { EnregistrementDriver } from './platform'

export class RefusEnregistrement extends Error {
  override name = 'RefusEnregistrement'
}

export function ouvrirLien(url: string, nom: string) {
  const a = document.createElement('a')
  a.href = url
  a.download = nom
  a.rel = 'noopener'
  document.body.appendChild(a)
  a.click()
  a.remove()
}

export const navigateurSimple: EnregistrementDriver = {
  telephone: false,
  selecteur: false,
  async enregistrer(s) {
    if ('url' in s) {
      ouvrirLien(s.url, s.nom)
      return 'confie'
    }
    const url = URL.createObjectURL(s.blob)
    ouvrirLien(url, s.nom)
    setTimeout(() => URL.revokeObjectURL(url), 60_000)
    return 'confie'
  },
}
