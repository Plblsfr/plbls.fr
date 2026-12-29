import { entracteApi, requestAt } from './api'
import { config } from './config'
import { app } from './store.svelte'

const RELECTURE = 45_000

class ATraiter {
  taniere = $state(0)
  private demandes = $state(0)
  films = $derived(app.movies && app.entracteMe?.permissions.admin ? this.demandes : 0)

  relire = async () => {
    const [demandes, taniere] = await Promise.all([
      app.movies && app.entracteMe?.permissions.admin ? entracteApi.adminRequests({ state: 'en_attente' }).then((r) => r.items.length, () => this.demandes) : 0,
      app.isAdmin && config.taniereApiUrl ? requestAt<{ total: number }>(config.taniereApiUrl, 'GET', '/api/attente/nombre').then((r) => r.total, () => this.taniere) : 0,
    ])
    this.demandes = demandes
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
