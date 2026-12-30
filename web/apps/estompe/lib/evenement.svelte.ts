import { api } from './api'
import { evenementDu, jourLocal, type Decor, type Evenement } from '../../../socle/lib/evenement'
import { prefs } from '../../../socle/lib/prefs.svelte'

export function appliquerDecor(decor: Decor | null, root = typeof document === 'undefined' ? undefined : document.documentElement) {
  if (!root) return
  if (decor) root.dataset.evenement = decor
  else delete root.dataset.evenement
}

class Evenements {
  liste = $state<Evenement[]>([])
  jour = $state(jourLocal(new Date()))
  actif = $derived(evenementDu(this.liste, this.jour))
  eteint = $derived(!!this.actif && prefs.decorsEteints.includes(this.actif.id))
  decor = $derived(this.actif && !this.eteint ? this.actif.decor : null)

  async charger() {
    try { this.remplacer((await api.evenements()).events) } catch { /* décor facultatif */ }
  }
  remplacer(l: unknown) { this.liste = Array.isArray(l) ? (l as Evenement[]) : [] }
  actualiserJour(d = new Date()) {
    const j = jourLocal(d)
    if (j !== this.jour) this.jour = j
  }
  basculer() {
    const e = this.actif
    if (!e) return
    const connus = prefs.decorsEteints.filter((id) => id !== e.id && this.liste.some((x) => x.id === id))
    prefs.decorsEteints = this.eteint ? connus : [...connus, e.id]
    prefs.save()
  }
}

export const evenements = new Evenements()
