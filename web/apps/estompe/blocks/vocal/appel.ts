export interface Appel { connexion: boolean; reconnexion: boolean; partage: boolean; sourd: boolean; muet: boolean; parle: boolean }

export function etatAppel(a: Appel): string {
  if (a.connexion) return 'Connexion…'
  if (a.reconnexion) return 'Reconnexion…'
  if (a.partage) return 'Tu partages ton écran'
  if (a.sourd) return "Tu n'entends pas le salon"
  if (!a.parle) return 'Tu écoutes'
  return a.muet ? 'Ton micro est coupé' : 'Ton micro est ouvert'
}
