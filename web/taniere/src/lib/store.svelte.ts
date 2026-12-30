import { lire, nomPersonne, type PageComptes } from './acces.svelte'

export interface Moi { sub: string; name: string; plbls: string; gateway: string; lock_minutes: number; version: string }

class Appli {
  moi = $state.raw<Moi | null>(null)
  private noms = $state.raw(new Map<string, string>())

  async lireNoms() {
    this.noms = new Map((await lire<PageComptes>('/accounts?limit=200')).accounts.map((c) => [c.sub, nomPersonne(c)]))
  }
  nomDuCompte = (sub: string) => this.noms.get(sub) ?? sub
}

export const app = new Appli()
