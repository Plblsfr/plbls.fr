import type { PersonneProposee } from '@plbls/ui-svelte'
import type { Component } from 'svelte'

export interface Destinataire extends PersonneProposee { personne?: string; compte?: string; serveur?: string }

export interface Cinema {
  ouvert(): boolean
  seance(ids: string[]): { film: string; libelle: string }
  Fenetre: Component<{ links: string[]; kind: 'cinema'; position?: number; onclose: () => void }>
}

export interface Messagerie {
  ouverte(): boolean
  moi(): { id: string; pseudo: string; nom: string } | undefined
  idDuCompte(sub?: string | null): string | undefined
  nomDuCompte(sub: string | null | undefined, nom: string): string
  nomDuSalon(serveur: string, salon: string): string | undefined
  personnes(): Destinataire[]
  salons(): Destinataire[]
  envoyer(d: Destinataire, contenu: string): Promise<string>
  cinema: Cinema
  Avatar: Component<{ pseudo: string; userId?: string; size?: 'sm' | 'lg' | '' }>
  ChoixDestinataire: Component<{ label: string; gens: Destinataire[]; choix?: string[]; recherche?: string; placeholder?: string; maxlength?: number; introuvable?: string; desactive?: boolean; vide?: string; occupe?: string; action?: string; onchoix?: (d: Destinataire) => void; element?: HTMLInputElement }, object, 'choix' | 'recherche' | 'element'>
}

let fournie: Messagerie | undefined

export const fournirMessagerie = (m: Messagerie | undefined) => { fournie = m }
export const messagerie = () => fournie
export const nomDuCompte = (sub: string | null | undefined, nom: string) => fournie?.nomDuCompte(sub, nom) ?? nom
