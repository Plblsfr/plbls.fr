const CLE = 'estompe.saisie.'

export function lireSaisie<T>(cle: string): T | null {
  try { return JSON.parse(localStorage.getItem(CLE + cle) ?? 'null') as T | null } catch { return null }
}

export function oublierSaisie(cle: string) {
  try { localStorage.removeItem(CLE + cle) } catch {}
}

export class Saisie<T> {
  valeur = $state() as T
  repris = $state(false)
  private depart = ''

  constructor(private cle: string, depart: T) {
    this.depart = JSON.stringify(depart)
    const garde = lireSaisie<T>(cle)
    this.valeur = garde ?? (JSON.parse(this.depart) as T)
    this.repris = garde !== null
  }

  garder() {
    const v = JSON.stringify(this.valeur)
    if (v === this.depart) oublierSaisie(this.cle)
    else try { localStorage.setItem(CLE + this.cle, v) } catch {}
  }

  abandonner() {
    this.valeur = JSON.parse(this.depart) as T
    this.repris = false
    oublierSaisie(this.cle)
  }

  enregistree(cle = this.cle) {
    oublierSaisie(this.cle)
    this.cle = cle
    this.depart = JSON.stringify(this.valeur)
    this.repris = false
  }
}
