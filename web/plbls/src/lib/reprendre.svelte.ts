import { untrack } from 'svelte'
import { app } from '../../../apps/estompe/lib/store.svelte'
import { servicesInscrits, type Reprise } from '../../../socle/registre'

const PATIENCE = 1000

class Reprendre {
  private inscrites = $state<Record<string, Reprise | undefined>>({})
  private maintenant = $state(Date.now())
  pret = $state(false)
  elements = $derived(servicesInscrits().map((s) => app.ouvert(s.id) && this.inscrites[s.id]).filter((r): r is Reprise => !!r))

  private async lire() {
    const now = this.maintenant = Date.now()
    await Promise.allSettled(servicesInscrits().map((s) => app.ouvert(s.id) && s.reprise?.(now).then((r) => (this.inscrites[s.id] = r))))
  }

  suivre = () => {
    $effect(() => {
      void servicesInscrits().map((s) => app.ouvert(s.id))
      if (Object.keys(app.attentes).length > Object.keys(app.pannes).length) return
      untrack(() => void this.lire().then(() => (this.pret = true)))
    })
    $effect(() => {
      const t = setTimeout(() => (this.pret = true), PATIENCE)
      return () => clearTimeout(t)
    })
  }
}

export const reprendre = new Reprendre()
