import { messageOf, notify } from '$socle/lib/ui'
import { ApiError } from '../../lib/api'
import { pg, type Schema, type Serveur } from './postgres'

class Etat {
  serveurs = $state.raw<Serveur[] | null>(null)
  schemas = $state.raw<Schema[] | null>(null)
  erreur = $state('')
  erreurBase = $state('')
  private base = ''

  lireServeurs = async () => {
    try { this.serveurs = await pg.serveurs(); this.erreur = '' } catch (e) { this.erreur = messageOf(e, 'Les bases de données n’ont pas pu être lues.') }
  }
  lireSchemas = async (serveur: string, base: string) => {
    const ici = `${serveur}/${base}`
    if (ici !== this.base) { this.schemas = null; this.erreurBase = '' }
    this.base = ici
    try {
      const lus = await pg.schemas(serveur, base)
      if (this.base === ici) { this.schemas = lus; this.erreurBase = '' }
    } catch (e) { if (this.base === ici) this.erreurBase = messageOf(e, 'Cette base n’a pas pu être lue.') }
  }
}
export const etat = new Etat()

export async function faire(serveur: string, base: string, sql: string, dit: string): Promise<boolean> {
  try {
    const faits = await pg.executer(serveur, base, sql)
    if (/^(UPDATE|DELETE) /.test(sql) && !faits[0]?.affected) { notify.fail('Cette ligne n’existe plus. Rien n’a changé.'); return false }
    notify.ok(dit)
    return true
  } catch (e) {
    if (!(e instanceof ApiError && e.code === 'proof_required')) notify.fail(messageOf(e, 'Rien n’a été confirmé. Relis la table avant de réessayer.'))
    return false
  }
}
