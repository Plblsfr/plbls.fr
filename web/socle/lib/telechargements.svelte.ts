import { platform, platformReady, type EnregistrementDriver, type FinEnregistrement, type SourceEnregistrement } from './platform'
import { prefs } from './prefs.svelte'
import { navigateurSimple, RefusEnregistrement } from './enregistrement'
import { notify } from './ui'

export type SourceTelechargement =
  | { url: string | (() => Promise<string>); nom: string; taille?: number | null }
  | { blob: Blob; nom: string }

export interface Telechargement {
  id: number
  nom: string
  recu: number
  total: number | null
  debut: number | null
  debit: number
  annuler: () => void
}

export function dureeLisible(ms: number): string {
  const s = Math.round(Math.max(0, ms) / 1000)
  if (s < 1) return 'moins d’une seconde'
  if (s < 60) return `${s} s`
  const m = Math.floor(s / 60)
  if (m < 60) return s % 60 ? `${m} min ${String(s % 60).padStart(2, '0')} s` : `${m} min`
  const h = Math.floor(m / 60)
  return m % 60 ? `${h} h ${String(m % 60).padStart(2, '0')} min` : `${h} h`
}

export const lisser = (ancien: number, mesure: number) => (ancien > 0 ? ancien * 0.7 + mesure * 0.3 : mesure)

export function tempsRestant(t: Pick<Telechargement, 'recu' | 'total' | 'debit'>): number | null {
  if (t.total == null || t.debit <= 0) return null
  return (Math.max(0, t.total - t.recu) / t.debit) * 1000
}

export const pilote = (): EnregistrementDriver => (platformReady() && platform.enregistrement) || navigateurSimple

export const demanderEmplacement = (driver: EnregistrementDriver = pilote()) => driver.selecteur && (prefs.telechargementDemander ?? !driver.telephone)

class Telechargements {
  liste = $state<Telechargement[]>([])
}

export const telechargements = new Telechargements()

let suivant = 0

async function resoudre(source: SourceTelechargement): Promise<SourceEnregistrement> {
  if ('blob' in source) return source
  const url = typeof source.url === 'string' ? source.url : await source.url()
  if (/^(blob|data):/.test(url)) return { blob: await (await fetch(url)).blob(), nom: source.nom }
  return { url, nom: source.nom, taille: source.taille ?? null }
}

export async function telecharger(source: SourceTelechargement, horloge: () => number = () => performance.now()): Promise<FinEnregistrement | null> {
  const driver = pilote()
  const controle = new AbortController()
  const id = ++suivant
  telechargements.liste.push({ id, nom: source.nom, recu: 0, total: 'blob' in source ? source.blob.size : source.taille ?? null, debut: null, debit: 0, annuler: () => controle.abort() })
  const t = telechargements.liste.find((x) => x.id === id)!
  let echantillon = { quand: 0, recu: 0 }
  try {
    const resolue = await resoudre(source)
    const fin = await driver.enregistrer(resolue, {
      demander: demanderEmplacement(driver),
      dossier: driver.dossier ? prefs.telechargementDossier : null,
      signal: controle.signal,
      progression(recu, total) {
        const maintenant = horloge()
        if (t.debut === null) {
          t.debut = maintenant
          echantillon = { quand: maintenant, recu }
        }
        t.recu = recu
        if (total != null) t.total = total
        if (maintenant - echantillon.quand >= 500) {
          t.debit = lisser(t.debit, ((recu - echantillon.recu) / (maintenant - echantillon.quand)) * 1000)
          echantillon = { quand: maintenant, recu }
        }
      },
    })
    if (fin === 'termine') notify.ok('blob' in resolue ? `${source.nom} enregistré` : `${source.nom} téléchargé en ${dureeLisible(horloge() - (t.debut ?? horloge()))}`)
    else if (fin === 'confie') notify.info(`Téléchargement de ${source.nom}…`)
    else if (controle.signal.aborted) notify.info(`Téléchargement de ${source.nom} annulé`)
    return fin
  } catch (e) {
    if (controle.signal.aborted) {
      notify.info(`Téléchargement de ${source.nom} annulé`)
      return 'annule'
    }
    if (e instanceof RefusEnregistrement) notify.fail(e.message)
    else notify.error(e, `Le téléchargement de ${source.nom} a échoué`)
    return null
  } finally {
    telechargements.liste = telechargements.liste.filter((x) => x.id !== id)
  }
}
