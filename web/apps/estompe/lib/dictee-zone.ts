export class ZoneDictee {
  private longueur: number

  constructor(private texte: string, private debut: number, fin = debut) { this.longueur = fin - debut }

  ecrire(actuel: string, dicte: string): { texte: string; curseur: number } | null {
    if (actuel !== this.texte && !this.suivre(actuel)) return null
    const avant = actuel.slice(0, this.debut)
    const apres = actuel.slice(this.debut + this.longueur)
    const insere = dicte && `${/\S$/.test(avant) ? ' ' : ''}${dicte}${/^[\p{L}\p{N}]/u.test(apres) ? ' ' : ''}`
    this.longueur = insere.length
    this.texte = avant + insere + apres
    return { texte: this.texte, curseur: this.debut + insere.length }
  }

  private suivre(actuel: string) {
    const connu = this.texte
    const max = Math.min(actuel.length, connu.length)
    let tete = 0
    while (tete < max && actuel[tete] === connu[tete]) tete++
    let queue = 0
    while (queue < max - tete && actuel[actuel.length - 1 - queue] === connu[connu.length - 1 - queue]) queue++
    if (connu.length - queue <= this.debut) this.debut += actuel.length - connu.length
    else if (tete < this.debut + this.longueur) return false
    return true
  }
}
