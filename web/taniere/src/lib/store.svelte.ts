import { api } from './api'
import type { AdminUser } from '$plbls/lib/types'

export interface Moi { sub: string; name: string; plbls: string; gateway: string; version: string }

class Appli {
  moi = $state.raw<Moi | null>(null)
  gens = $state.raw<AdminUser[]>([])

  async relireGens() {
    this.gens = await api.adminUsers('')
  }
  duCompte(sub: string | null | undefined): AdminUser | undefined {
    return sub ? this.gens.find((g) => g.sub === sub) : undefined
  }
  nomDe(id: string, secours: string): string {
    const g = this.gens.find((x) => x.id === id)
    return g?.name || g?.pseudo || secours
  }
  nomDuCompte(sub: string | null | undefined, secours: string): string {
    const g = this.duCompte(sub)
    return g?.name || g?.pseudo || secours
  }
}

export const app = new Appli()
