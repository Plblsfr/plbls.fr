import type { ReportInput } from '../../lib/types'
import { config } from '../../lib/config'
import { reportPlatform } from '../../blocks/signalements/report'

export interface Idee { titre: string; pourquoi: string; page: string; adresse: string; vue: string; changements: string[]; rapport: string; images: Blob[] }

const RAPPORT_MAX = 38000
const COUPE = '\n\n(La suite est trop longue pour être jointe.)'
const texte = (v: unknown, max: number) => (typeof v === 'string' ? v.trim().slice(0, max) : '')

export const adresseAtelier = (web = config.webUrl) => `${web || location.origin}/atelier/`

export function lireIdee(d: unknown): Idee | null {
  const i = d as Partial<Idee> | null
  const titre = texte(i?.titre, 90)
  if (!i || !titre || !Array.isArray(i.changements)) return null
  return {
    titre, pourquoi: texte(i.pourquoi, 1500), page: texte(i.page, 120), adresse: texte(i.adresse, 200), vue: texte(i.vue, 80), rapport: texte(i.rapport, 400000),
    changements: i.changements.map((c) => texte(c, 300)).filter(Boolean),
    images: Array.isArray(i.images) ? i.images.filter((b) => b instanceof Blob && b.type.startsWith('image/')).slice(0, 2) : [],
  }
}

const octets = (t: string) => new TextEncoder().encode(t)
const couper = (t: string) => (octets(t).length <= RAPPORT_MAX ? t : new TextDecoder().decode(octets(t).slice(0, RAPPORT_MAX)).replace(/\uFFFD+$/, '') + COUPE)

export function signalementDe(i: Idee, fichiers: string[]): ReportInput {
  const liste = i.changements.map((c) => `- ${c}`).join('\n')
  const description = [i.pourquoi, `Page : ${i.page} (${i.vue})`, `Ce qui change :\n${liste}`].filter(Boolean).join('\n\n')
  return {
    title: i.titre, category: 'interface', platform: reportPlatform(), file_ids: fichiers,
    description: description.length > 3900 ? `${description.slice(0, 3900)}…` : description,
    tech: { Page: i.page, Adresse: i.adresse, Vue: i.vue, Version: __APP_VERSION__ }, logs: couper(i.rapport),
  }
}
