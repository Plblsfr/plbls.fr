import type { IconName } from '@plbls/ui-svelte'
import type { Component } from 'svelte'

export interface LienService { href: string; label: string; actif: boolean; compte?: number; alerte?: boolean; nouveau?: string; groupe?: string }
export interface Contenu { id: string; titre: string; detail?: string; mots?: string; ouvrir(): void }
export type Source = { id: string; titre: string; icone: IconName } & ({ lire(): Promise<Contenu[]> } | { chercher(q: string): Promise<Contenu[]> })
export const CONTENUS_MAX = 5
export interface Reprise { id: string; icone: IconName; titre: string; detail: string; href: string }
export interface MoiService { sub: string; name?: string; permissions: { access: boolean } }
export interface GenrePartageable { phrase: string; icone: IconName; lire(id: string): Promise<{ titre: string; detail: string } | null> }

export type GenreBadge = 'movie' | 'season' | 'series'
export interface BadgeRef { kind: GenreBadge; title_id: string; season: number | null; obtained_at: string }
export interface BadgeGagne {
  kind: GenreBadge
  title_id: string
  season: number | null
  title: string
  season_title: string | null
  year: number | null
  poster: boolean
  season_poster: boolean
  episodes: number | null
  duration: number | null
  obtained_at: string
}
export interface Badges { ouvert(): boolean; fiche(titre: string): string; Ligne: Component<{ badge: BadgeRef }>; Carte: Component<{ badge: BadgeGagne }> }
export interface ProfilPublic {
  Carte: Component<{ id: string; mien?: boolean; onregler?: () => void }>
  reglages: string
  charger(): void
  montre(cle: string): boolean | undefined
  montrer(cle: string, oui: boolean): Promise<void>
}
export type CartePartage = Component<{ id: string; message: string; onintegre?: (integre: boolean) => void }>
export interface HorsLigne {
  nombre(): number
  rien: string
  absent: string
  demande(section?: string, id?: string): string | undefined
  contient(id: string): Promise<boolean>
  Page: Component<{ id: string }>
  Liste: Component
}

export interface ServiceInscrit {
  id: string
  nom: string
  quoi: string
  titre: string
  nomLong: string
  mots: string
  icone: IconName
  adresse: string
  configure(): boolean
  autonome?: { connecte(): boolean; DemandeAcces?: Component<{ service: string; onouvert: () => void }> }
  moi(): Promise<MoiService>
  apresAcces?(moi: MoiService | null, ouvert: boolean): void
  pourCompte?(id: string): void
  espace(): Promise<{ default: Component<{ section?: string; id?: string; detail?: string; requete?: string }> }>
  onglets(section?: string, id?: string): LienService[]
  signal?(): { nombre?: number; pastille?: string }
  veille?: { demarrer(): void; arreter(): void }
  reglages?: string[]
  motsDesPages?: Record<string, string>
  contenus?: Source
  reprise?(maintenant: number): Promise<Reprise | undefined>
  partages?: Record<string, GenrePartageable>
  cartes?: Record<string, CartePartage>
  carteApplication?: Component
  horsLigne?: HorsLigne
  suivreUtilisation?(lieu: () => string): () => void
  profil?: ProfilPublic
  badges?: Badges
  photos?: { action: string; recevoir(fichiers: File[]): void; fenetre(): Promise<{ default: Component<{ depot?: boolean; onclose: () => void }> }> }
}

const inscrits = new Map<string, ServiceInscrit>()

export const inscrire = (s: ServiceInscrit) => void inscrits.set(s.id, s)
export const servicesInscrits = () => [...inscrits.values()]
export const serviceInscrit = (id: string) => inscrits.get(id)

export function offre<K extends 'profil' | 'badges' | 'suivreUtilisation'>(quoi: K) {
  const service = servicesInscrits().find((s) => s[quoi] && s.configure())
  return service && { service, [quoi]: service[quoi]! } as { service: ServiceInscrit } & { [P in K]: NonNullable<ServiceInscrit[P]> }
}

const RECENT = 30 * 86_400_000
export const recent = (iso: string, maintenant: number) => maintenant - Date.parse(iso) < RECENT
