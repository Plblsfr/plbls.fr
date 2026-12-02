import type { Component, Snippet } from 'svelte'

export const NOMS_ICONES_QUAI = ['actualise', 'alerte', 'bas', 'boite', 'cadenas', 'chart', 'cle', 'cloche', 'copie', 'globe', 'histoire', 'lecture', 'oeil', 'onde', 'pause', 'plus', 'reglages', 'telecharge', 'x'] as const
export type NomIconeQuai = (typeof NOMS_ICONES_QUAI)[number]

export type MethodeQuai = 'GET' | 'POST' | 'PUT' | 'DELETE'

export interface ErreurApiQuai extends Error { status: number; code: string; data?: Record<string, unknown> }

export interface ClientQuai {
  requete<T>(methode: MethodeQuai, chemin: string, corps?: unknown): Promise<T>
  flux(chemin: string, signal: AbortSignal): Promise<ReadableStream<Uint8Array>>
}

export interface NotificationsQuai {
  ok(message: string): void
  info(message: string): void
  error(erreur: unknown, defaut?: string): void
  fail(message: string): void
}

export interface DemandeConfirmation {
  titre: string
  message?: string
  action?: string
  destructif?: boolean
  saisie?: { label: string; valeur?: string; exiger?: string }
  case?: string
}

export interface NavigationQuai {
  lien(section?: string, id?: string): string
  aller(href: string): void
}

export interface ComposantsQuai {
  Icone: Component<{ name: NomIconeQuai; size?: number }>
  Chargement: Component<object>
  Fenetre: Component<{ title: string; wide?: boolean; onclose: () => void; children: Snippet }>
}

export interface HoteQuai {
  client: ClientQuai
  notifications: NotificationsQuai
  confirmer(demande: DemandeConfirmation): Promise<boolean>
  messageErreur(erreur: unknown, defaut?: string): string
  navigation: NavigationQuai
  composants: ComposantsQuai
}

let courant: HoteQuai | null = null

export function installerHoteQuai(h: HoteQuai) { courant = h }

export function hote(): HoteQuai {
  if (!courant) throw new Error('Quai : aucun hôte installé (installerHoteQuai).')
  return courant
}

export const estErreurApi = (e: unknown): e is ErreurApiQuai => e instanceof Error && typeof (e as Partial<ErreurApiQuai>).status === 'number' && typeof (e as Partial<ErreurApiQuai>).code === 'string'

export const requete = <T>(methode: MethodeQuai, chemin: string, corps?: unknown) => hote().client.requete<T>(methode, chemin, corps)
export const flux = (chemin: string, signal: AbortSignal) => hote().client.flux(chemin, signal)

export const notify: NotificationsQuai = {
  ok: (m) => hote().notifications.ok(m),
  info: (m) => hote().notifications.info(m),
  error: (e, defaut) => hote().notifications.error(e, defaut),
  fail: (m) => hote().notifications.fail(m),
}

export const confirmer = (d: DemandeConfirmation) => hote().confirmer(d)
export const messageOf = (e: unknown, defaut?: string) => hote().messageErreur(e, defaut)
export const hrefs = { quai: (section?: string, id?: string) => hote().navigation.lien(section, id) }
export const router = { go: (href: string) => hote().navigation.aller(href) }
