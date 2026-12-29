import { messageOf, notify } from '$plbls/lib/ui'
import { ApiError, requestAt } from '../../lib/api'
import { changements, type Donnees, type Entree, entrees, type Groupe, type Modif, type Modifs, nouveaux, type Site, TIRAGE, type Tirage } from './variables'

const appel = <T>(methode: string, chemin = '', corps?: unknown) => requestAt<T>('', methode, `/api/variables${chemin}`, corps)
const dire = (e: unknown, defaut: string) => (e instanceof ApiError && e.message ? e.message : messageOf(e, defaut))

const RECENTE = 10

class Etat {
  donnees = $state.raw<Donnees | null>(null)
  erreur = $state('')
  actualise = $state(0)
  nonRegle = $state(false)
  modifs = $state.raw<Modifs>({})
  tirages = $state.raw<Record<string, Tirage>>({})
  revelees = $state.raw<Record<string, string>>({})
  ouverte = $state('')
  envoi = $state<'' | 'enregistrer' | 'redeployer'>('')
  echec = $state('')

  entrees = $derived(this.donnees ? entrees(this.donnees, this.modifs) : [])
  touches = $derived([...new Set(this.entrees.flatMap((e) => e.touches))])
  attendent = $derived(this.donnees?.pending ?? [])
  aRelancer = $derived([...new Set([...this.touches, ...this.attendent])])

  lire = async (fraiche = false): Promise<void> => {
    if (fraiche) this.actualise++
    try {
      const lues = await appel<Donnees>('GET', fraiche ? '?fresh=true' : '')
      if (!this.donnees || lues.stored >= this.donnees.stored) this.donnees = lues
      if (fraiche || lues.age < RECENTE) this.erreur = ''
    } catch (e) {
      this.nonRegle = e instanceof ApiError && ['coolify_absent', 'depot_absent'].includes(e.code)
      this.erreur = dire(e, 'Coolify ne répond pas pour le moment.')
    } finally {
      if (fraiche) this.actualise--
    }
  }

  ouvrir = async (): Promise<void> => {
    await this.lire()
    if (this.donnees && this.donnees.age >= RECENTE) await this.lire(true)
  }

  modifier(nom: string, modif: Modif) {
    const { [nom]: avant, ...reste } = this.modifs
    const m = { ...avant, ...modif }
    if (m.valeur === undefined) delete m.valeur
    if (m.services === undefined) delete m.services
    this.modifs = Object.keys(m).length ? { ...reste, [nom]: m } : reste
  }

  ecrire(e: Entree, valeur: string) {
    const avant = e.differe ? null : (e.vars[0].value ?? this.revelees[e.nom] ?? null)
    const garde = valeur === avant || (valeur === '' && e.secret && avant === null)
    this.modifier(e.nom, { valeur: garde ? undefined : valeur })
  }

  donner(e: Entree, service: string, oui: boolean) {
    const services = oui ? [...e.services, service] : e.services.filter((s) => s !== service)
    const pareil = services.length === e.origine.length && services.every((s) => e.origine.includes(s))
    if (!e.places.length && !services.length) this.oublier([e.nom])
    else this.modifier(e.nom, { services: pareil ? undefined : services })
  }

  oublier(noms: string[]) {
    this.modifs = Object.fromEntries(Object.entries(this.modifs).filter(([n]) => !noms.includes(n)))
  }

  tirer(nom: string, change: Partial<Tirage> = {}): Tirage {
    const t = { ...(this.tirages[nom] ?? TIRAGE), ...change }
    this.tirages = { ...this.tirages, [nom]: t }
    return t
  }

  async reveler(e: Entree, service?: string): Promise<string | null> {
    try {
      const place = service ?? e.places.find((p) => p.filled && !p.locked)?.service
      const nom = e.vars.find((v) => v.places.some((p) => p.service === place))?.name ?? e.vars[0].name
      const { value } = await appel<{ value: string }>('POST', '/reveler', { name: nom, service: place })
      if (!service) this.revelees = { ...this.revelees, [e.nom]: value }
      return value
    } catch (err) {
      notify.fail(dire(err, 'La valeur n’a pas pu être lue.'))
      return null
    }
  }

  private async regler<C extends 'rotations' | 'groups' | 'sites'>(cle: C, valeur: Donnees[C]): Promise<boolean> {
    try {
      await appel('PUT', `/reglages/${cle}`, valeur)
      if (this.donnees) this.donnees = { ...this.donnees, [cle]: valeur }
      return true
    } catch (e) {
      notify.fail(dire(e, 'Le réglage n’a pas été gardé.'))
      return false
    }
  }

  tourner = (e: Entree, jours: number) => this.regler('rotations', { ...this.donnees!.rotations, ...Object.fromEntries(e.vars.map((v) => [v.name, jours])) })
  sites = (l: Site[]) => this.regler('sites', l)
  async grouper(groupes: Groupe[], touches: Entree[]) {
    if (!(await this.regler('groups', groupes))) return false
    this.oublier(touches.map((e) => e.nom))
    this.ouverte = ''
    return true
  }

  async oublierAttente() {
    try {
      await appel('DELETE', '/attente')
      if (this.donnees) this.donnees = { ...this.donnees, pending: [] }
    } catch (e) {
      notify.fail(dire(e, 'Rien n’a changé. Réessaie.'))
    }
  }

  async appliquer(geste: 'enregistrer' | 'redeployer'): Promise<string[] | null> {
    this.envoi = geste
    this.echec = ''
    try {
      const partis = this.modifs
      const { restarting } = await appel<{ restarting: string[] }>('POST', '/appliquer', { save_only: geste === 'enregistrer', changes: this.entrees.flatMap(changements) })
      this.revelees = {}
      this.ouverte = ''
      await this.lire()
      this.modifs = nouveaux(this.modifs, partis)
      return restarting
    } catch (e) {
      this.echec = dire(e, 'Rien n’a été confirmé. Vérifie la connexion, puis réessaie.')
      void this.lire(true)
      return null
    } finally {
      this.envoi = ''
    }
  }
}

export const etat = new Etat()
