import type { PersonneProposee } from '@plbls/ui-svelte'
import type { Component } from 'svelte'

export interface Destinataire extends PersonneProposee { personne?: string; compte?: string; serveur?: string }

export interface Messagerie {
  idDuCompte(sub?: string | null): string | undefined
  nomDuCompte(sub: string | null | undefined, nom: string): string
  personnes(): Destinataire[]
  salons(): Destinataire[]
  envoyer(d: Destinataire, contenu: string): Promise<string>
  Avatar: Component<{ pseudo: string; userId?: string; size?: 'sm' | 'lg' | '' }>
  ChoixDestinataire: Component<{ label: string; gens: Destinataire[]; choix?: string[]; recherche?: string; placeholder?: string; maxlength?: number; introuvable?: string; desactive?: boolean; vide?: string; element?: HTMLInputElement }, object, 'choix' | 'recherche' | 'element'>
}

let fournie: Messagerie | undefined

export const fournirMessagerie = (m: Messagerie | undefined) => { fournie = m }
export const messagerie = () => fournie
export const nomDuCompte = (sub: string | null | undefined, nom: string) => fournie?.nomDuCompte(sub, nom) ?? nom
