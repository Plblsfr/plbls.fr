import { requestAt } from '../../../apps/estompe/lib/api'
import { config } from '../../../socle/lib/config'
import { app } from '../../../apps/estompe/lib/store.svelte'

const RELECTURE = 45_000

class ATraiter {
  taniere = $state(0)

  relire = async () => {
    this.taniere = app.isAdmin && config.taniereApiUrl ? await requestAt<{ total: number }>(config.taniereApiUrl, 'GET', '/api/attente/nombre').then((r) => r.total, () => this.taniere) : 0
  }

  suivre = () => {
    const visible = () => { if (document.visibilityState === 'visible') void this.relire() }
    const t = setInterval(visible, RELECTURE)
    document.addEventListener('visibilitychange', visible)
    return () => { clearInterval(t); document.removeEventListener('visibilitychange', visible) }
  }
}

export const aTraiter = new ATraiter()
