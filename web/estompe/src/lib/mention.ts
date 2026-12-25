import { sansAccents } from '@plbls/ui-svelte'

/** Mention en cours de frappe juste avant le curseur : « @ab » → { start, query: 'ab' }. */
export function mentionAt(text: string, caret: number): { start: number; query: string } | null {
  const m = /(^|[^A-Za-z0-9_.-])@([\p{L}\p{N}_.-]{0,20})$/u.exec(text.slice(0, caret))
  if (!m) return null
  return { start: caret - m[2].length - 1, query: m[2] }
}

/** Remplace la mention en cours par @pseudo suivi d'une espace. */
export function insertMention(text: string, caret: number, start: number, pseudo: string): { text: string; caret: number } {
  const inserted = `@${pseudo} `
  return { text: text.slice(0, start) + inserted + text.slice(caret), caret: start + inserted.length }
}

/** Pseudos proposés : ceux dont le pseudo ou le nom affiché commence par la saisie d'abord, puis ceux qui la contiennent ; jamais soi-même. */
export function suggest(query: string, pseudos: string[], me: string, nomDe: (pseudo: string) => string = (p) => p, max = 6): string[] {
  const q = sansAccents(query)
  const list = pseudos.filter((p) => p !== me).map((p) => ({ p, noms: [sansAccents(p), sansAccents(nomDe(p))] }))
  const debute = (x: { noms: string[] }) => x.noms.some((n) => n.startsWith(q))
  return [...list.filter(debute), ...list.filter((x) => !debute(x) && x.noms.some((n) => n.includes(q)))].map((x) => x.p).slice(0, max)
}

export const SEUIL_CONFIRMATION = 10

export type Groupe = 'tous' | 'présents'
export const GROUPES: Record<string, string> = { tous: 'tout le salon', présents: 'membres en ligne' }
const MOTS: Record<string, Groupe> = { tous: 'tous', everyone: 'tous', présents: 'présents', presents: 'présents', here: 'présents' }
export const MOTS_DE_GROUPE = Object.keys(MOTS)
export const groupeDe = (mot: string): Groupe | undefined => MOTS[mot.toLowerCase()]

export function groupesCites(text: string): Groupe[] {
  const sans = text.replace(/```[\s\S]*?(?:```|$)|`[^`\n]*`/g, ' ')
  return [...new Set([...sans.matchAll(/(?:^|[^A-Za-z0-9_.-])@(everyone|here|tous|pr[ée]sents)(?![\p{L}\p{N}_])/giu)].map((m) => groupeDe(m[1])!))]
}

export function ajouterMention(text: string, pseudo: string): string {
  const avant = text && !/\s$/.test(text) ? `${text} ` : text
  return `${avant}@${pseudo} `
}
