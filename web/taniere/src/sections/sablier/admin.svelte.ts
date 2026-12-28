import { messageDe, type Personne, type Personnes } from '$plbls/sections/sablier/sablier'
import { adminApi } from './api'

export class EtatAdmin {
  personnes = $state.raw<Personnes | null>(null)
  erreur = $state('')

  constructor(private api: Pick<typeof adminApi, 'personnes' | 'effacer'> = adminApi) {}

  async charger() {
    try { this.personnes = await this.api.personnes(); this.erreur = '' } catch (e) { this.erreur = messageDe(e) }
  }

  trouver(sub: string): Personne | undefined { return this.personnes?.people.find((p) => p.sub === sub) }

  async effacer(sub: string) {
    await this.api.effacer(sub)
    await this.charger()
  }

  reinitialiser() { this.personnes = null; this.erreur = '' }
}

export const admin = new EtatAdmin()
