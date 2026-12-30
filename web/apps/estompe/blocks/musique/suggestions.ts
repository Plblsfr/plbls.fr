import type { MusicMeta, MusicSuggestion } from '../../lib/types'

const SUGGESTIONS = 5

type Morceau = Pick<MusicMeta, 'title' | 'artist'>

const compacter = (s: string) => s.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '')
export const cleMorceau = (m: Morceau) => `${compacter(m.artist)}\n${compacter(m.title)}`

export function melanger(listes: MusicSuggestion[][], exclus: Set<string>): MusicSuggestion[] {
  const vus = new Set(exclus)
  const choix: MusicSuggestion[] = []
  const longueur = Math.max(0, ...listes.map((l) => l.length))
  for (let i = 0; i < longueur; i++) {
    for (const l of listes) {
      const m = l[i]
      if (!m || vus.has(cleMorceau(m))) continue
      vus.add(cleMorceau(m))
      choix.push(m)
      if (choix.length === SUGGESTIONS) return choix
    }
  }
  return choix
}

export const rechercheDe = (m: Morceau) => [...`${m.artist} ${m.title}`].slice(0, 100).join('')
