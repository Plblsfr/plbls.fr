import { origine, type AppVue, type Effet, type Explication, type PermissionVue, type RegleSaisie, type RegleVue } from './acces.svelte'

export const PLBLS = 'estompe:access'

export const permissionsDe = (a: AppVue): PermissionVue[] => a.permissions.filter((p) => !p.obsolete_at)
export const entreeDe = (a: AppVue): PermissionVue | undefined => permissionsDe(a).find((p) => p.key === 'access') ?? permissionsDe(a)[0]
export const servicesDe = (apps: AppVue[]) => apps.flatMap((a) => { const entree = entreeDe(a); return entree ? [{ app: a, entree }] : [] })

export const ouvert = (e: Explication | undefined) => e?.state === 'autorise' || e?.state === 'partiel'

export function sourceDe(e: Explication | undefined): string {
  if (!e?.rules.length) return 'Aucun rôle ne le donne'
  const cherche: Effet = ouvert(e) ? 'allow' : 'deny'
  const regles = e.rules.filter((r) => r.effect === cherche)
  if (!regles.length) return 'Aucun rôle ne le donne'
  if (regles.some((r) => r.source.kind === 'compte')) return cherche === 'allow' ? 'Donné à la main' : 'Retiré à la main'
  const s = origine(regles[0].source)
  return cherche === 'allow' ? `Par ${s === 'Tout le monde' ? 'le rôle Tout le monde' : `le ${s}`}` : `Refusé par le ${s}`
}

export interface Bascule { supprimer: string[]; creer: Effet | null; bloque: string }

export function basculer(e: Explication | undefined, permission: string, duCompte: RegleVue[], ouvrir: boolean): Bascule {
  const miennes = duCompte.filter((r) => r.permission === permission && r.resource === '*' && r.effect === (ouvrir ? 'deny' : 'allow'))
  const autres = (e?.rules ?? []).filter((r) => r.source.kind !== 'compte' && r.resource === '*')
  const refus = autres.find((r) => r.effect === 'deny')
  const accord = autres.some((r) => r.effect === 'allow')
  return {
    supprimer: miennes.map((r) => r.id),
    creer: ouvrir ? (accord || refus ? null : 'allow') : accord && !refus ? 'deny' : null,
    bloque: ouvrir && refus ? origine(refus.source) : '',
  }
}

const cle = (r: RegleSaisie) => `${r.permission}|${r.resource}|${r.effect}`
export const donne = (regles: RegleSaisie[], permission: string) => regles.some((r) => cle(r) === `${permission}|*|allow`)

export function cocher(regles: RegleSaisie[], permission: string, on: boolean): RegleSaisie[] {
  const reste = regles.filter((r) => r.permission !== permission || r.resource !== '*')
  return on ? [...reste, { permission, resource: '*', effect: 'allow' }] : reste
}

export function cocherService(regles: RegleSaisie[], a: AppVue, on: boolean): RegleSaisie[] {
  const entree = entreeDe(a)
  if (on) return entree ? cocher(regles, entree.name, true) : regles
  return regles.filter((r) => r.resource !== '*' || r.effect !== 'allow' || !a.permissions.some((p) => p.name === r.permission))
}

export const memesRegles = (a: RegleSaisie[], b: RegleSaisie[]) => a.length === b.length && new Set([...a, ...b].map(cle)).size === a.length
