import { requestAt } from '../../../apps/estompe/lib/api'
import { config } from '../../../socle/lib/config'
import { app } from '../../../apps/estompe/lib/store.svelte'
import { servicesInscrits } from '../../../socle/registre'

const RELECTURE = 45_000

class ATraiter {
  taniere = $state(0)

  relire = async () => {
    const [taniere] = await Promise.all([
      app.isAdmin && config.taniereApiUrl ? requestAt<{ total: number }>(config.taniereApiUrl, 'GET', '/api/attente/nombre').then((r) => r.total, () => this.taniere) : 0,
      ...servicesInscrits().map((s) => app.ouvert(s.id) && s.relireSignal?.()),
    ])
    this.taniere = taniere
  }

  suivre = () => {
    const visible = () => { if (document.visibilityState === 'visible') void this.relire() }
    const t = setInterval(visible, RELECTURE)
    document.addEventListener('visibilitychange', visible)
    return () => { clearInterval(t); document.removeEventListener('visibilitychange', visible) }
  }
}

export const aTraiter = new ATraiter()
