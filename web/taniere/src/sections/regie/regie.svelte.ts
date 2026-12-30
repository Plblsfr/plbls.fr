import { ApiError } from '../../lib/api'
import { notify } from '$socle/lib/ui'
import { CHUNK, regieApi, type DepositFile, type Downloads } from './regie'

type Lire = (since?: number) => Promise<Downloads>

/** Suivi en direct des téléchargements : chaque appel attend côté serveur le prochain changement, et le suivant part aussitôt. */
export class Suivi {
  data = $state.raw<Downloads | null>(null)
  failed = $state('')
  private tour = 0
  private echecs = 0

  constructor(private lire: Lire = regieApi.downloads, private pause: (ms: number) => Promise<void> = (ms) => new Promise((r) => setTimeout(r, ms))) {}

  start() {
    const tour = ++this.tour
    void this.boucle(tour)
  }

  stop() { this.tour++ }

  private async boucle(tour: number) {
    while (tour === this.tour) {
      try {
        const d = await this.lire(this.data?.version)
        if (tour !== this.tour) return
        this.data = d.torrents || !this.data ? d : { ...this.data, version: d.version, error: d.error }
        this.failed = ''
        this.echecs = 0
      } catch (e) {
        if (tour !== this.tour) return
        if (e instanceof ApiError && (e.status === 401 || e.status === 403)) { this.failed = e.message; return }
        if (!(e instanceof ApiError && e.code === 'timeout')) {
          this.failed = 'Le suivi ne répond plus. Nouvel essai dans quelques secondes.'
          this.echecs++
          await this.pause(Math.min(1000 * 2 ** (this.echecs - 1), 15_000))
        }
      }
    }
  }
}

type Envoyer = (offset: number, morceau: Blob, reset: boolean) => Promise<{ received: number }>

/**
 * Envoie un fichier par morceaux à partir de `recu` (0 avec `remplacer` : le fichier repart du début). Un refus `bad_offset` donne la position
 * à reprendre ; une coupure réseau est retentée sans limite, toutes les quinze secondes au plus, une autre panne trois fois par morceau.
 * `suivre` reçoit le nombre d'octets reçus par le serveur, `attente` dit si l'on attend le réseau.
 */
export async function envoyerFichier(fichier: Blob, recu: number, envoyer: Envoyer, suivre: (recu: number) => void, options: { remplacer?: boolean; taille?: number; pause?: (ms: number) => Promise<void>; arret?: () => boolean; attente?: (oui: boolean) => void } = {}) {
  const taille = options.taille ?? CHUNK
  const pause = options.pause ?? ((ms: number) => new Promise<void>((r) => setTimeout(r, ms)))
  let position = options.remplacer ? 0 : recu
  let reset = !!options.remplacer
  let echecs = 0
  if (fichier.size === 0 && reset) { await envoyer(0, fichier.slice(0, 0, 'application/octet-stream'), true); suivre(0); return }
  while (position < fichier.size) {
    if (options.arret?.()) throw new ApiError(0, 'cancelled', 'Envoi interrompu.')
    try {
      const r = await envoyer(position, fichier.slice(position, position + taille, 'application/octet-stream'), reset)
      position = r.received
      reset = false
      echecs = 0
      options.attente?.(false)
    } catch (e) {
      if (e instanceof ApiError && e.code === 'bad_offset' && typeof e.data.received === 'number') { position = e.data.received; reset = false }
      else if (e instanceof ApiError && e.status >= 400 && e.status < 500) throw e
      else {
        const coupure = !(e instanceof ApiError) || e.status === 0 || [502, 503, 504].includes(e.status)
        if (++echecs > 3 && !coupure) throw e
        if (coupure) options.attente?.(true)
        await pause(Math.min(1000 * 2 ** (echecs - 1), 15_000))
      }
    }
    suivre(position)
  }
}

export type Envoi = { progress: Record<number, number>; attente: boolean; arret: boolean }

/** Envois en cours, par dépôt : ils continuent quand on change de page, tant que l'app reste ouverte. */
export const envois = $state<Record<string, Envoi | undefined>>({})

export async function envoyerDepot(id: string, taches: { cible: DepositFile; fichier: Blob }[], remplacer: boolean) {
  envois[id] = { progress: {}, attente: false, arret: false }
  const envoi = envois[id]!
  try {
    for (const { cible, fichier } of taches) {
      await envoyerFichier(fichier, cible.received, (offset, morceau, reset) => regieApi.sendChunk(id, cible.index, offset, morceau, reset), (recu) => (envoi.progress[cible.index] = recu), { remplacer, arret: () => envoi.arret, attente: (oui) => (envoi.attente = oui) })
    }
  } catch (e) {
    if (!(e instanceof ApiError && e.code === 'cancelled')) notify.error(e, 'L’envoi s’est interrompu, il reprendra où il s’est arrêté')
  } finally { delete envois[id] }
}
