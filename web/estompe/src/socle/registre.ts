import type { IconName } from '@plbls/ui-svelte'
import type { Component } from 'svelte'

export interface LienService { href: string; label: string; actif: boolean; compte?: number; alerte?: boolean; nouveau?: string; groupe?: string }
export interface Contenu { id: string; titre: string; detail?: string; mots?: string; ouvrir(): void }
export type Source = { id: string; titre: string; icone: IconName } & ({ lire(): Promise<Contenu[]> } | { chercher(q: string): Promise<Contenu[]> })
export interface Reprise { id: string; icone: IconName; titre: string; detail: string; href: string }
export interface MoiService { sub: string; name?: string; permissions: { access: boolean } }
export interface GenrePartageable { phrase: string; icone: IconName; lire(id: string): Promise<{ titre: string; detail: string } | null> }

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
  moi(): Promise<MoiService>
  apresAcces?(moi: MoiService | null, ouvert: boolean): void
  espace(): Promise<{ default: Component<{ section?: string; id?: string; detail?: string; requete?: string }> }>
  onglets(section?: string, id?: string): LienService[]
  reglages?: string[]
  motsDesPages?: Record<string, string>
  contenus?: Source
  reprise?(maintenant: number): Promise<Reprise | undefined>
  partages?: Record<string, GenrePartageable>
  photos?: { action: string; recevoir(fichiers: File[]): void; fenetre(): Promise<{ default: Component<{ depot?: boolean; onclose: () => void }> }> }
}

const inscrits = new Map<string, ServiceInscrit>()

export const inscrire = (s: ServiceInscrit) => void inscrits.set(s.id, s)
export const servicesInscrits = () => [...inscrits.values()]
export const serviceInscrit = (id: string) => inscrits.get(id)

const RECENT = 30 * 86_400_000
export const recent = (iso: string, maintenant: number) => maintenant - Date.parse(iso) < RECENT
