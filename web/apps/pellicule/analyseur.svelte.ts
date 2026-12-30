import { platform } from '../../socle/lib/platform'
import { message, pelliculeApi, type AAnalyser, type AnalyseDepot } from './api'

const CLE = 'pellicule.analyse'
interface EtatVision { pret: boolean; telecharge: number; total: number; erreur: string | null }

export const choisirImage = (a: AAnalyser) => (a.preview ? 'preview' : a.thumbnail ? 'thumbnail' : null)

class Analyseur {
  actif = $state(typeof localStorage !== 'undefined' && localStorage.getItem(CLE) === '1')
  enCours = $state(false)
  restants = $state<number | null>(null)
  vision = $state<EtatVision | null>(null)
  erreur = $state('')
  private arret = false

  get disponible() { return !!platform.ia }

  activer(oui: boolean) {
    this.actif = oui
    localStorage.setItem(CLE, oui ? '1' : '0')
    if (oui) void this.lancer()
    else this.arret = true
  }

  async lancer() {
    const ia = platform.ia
    if (!ia || !this.actif || this.enCours) return
    this.enCours = true
    this.arret = false
    this.erreur = ''
    const suivi = setInterval(() => void ia.invoke<EtatVision>('vision_etat').then((e) => (this.vision = e), () => {}), 1000)
    try {
      await ia.invoke('vision_preparer')
      this.vision = await ia.invoke<EtatVision>('vision_etat')
      clearInterval(suivi)
      while (!this.arret) {
        const lot = await pelliculeApi.aAnalyser(10)
        this.restants = lot.remaining
        if (!lot.media.length) break
        for (const a of lot.media) {
          if (this.arret) break
          const v = choisirImage(a)
          let depot: AnalyseDepot = { labels: [], faces: [] }
          if (v) {
            const octets = new Uint8Array(await (await pelliculeApi.octets(a.id, v)).arrayBuffer())
            depot = await ia.invoke<AnalyseDepot>('vision_analyser', octets as unknown as Record<string, unknown>).catch(() => depot)
          }
          await pelliculeApi.deposerAnalyse(a.id, depot)
          this.restants = Math.max(0, (this.restants ?? 1) - 1)
        }
      }
    } catch (e) {
      this.erreur = typeof e === 'string' ? e : message(e, e instanceof Error ? e.message : 'L’analyse s’est arrêtée.')
    } finally {
      clearInterval(suivi)
      this.enCours = false
    }
  }
}

export const analyseur = new Analyseur()
