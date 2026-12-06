import type { InvokeArgs, InvokeOptions } from '@tauri-apps/api/core'
import type { EnregistrementDriver } from '../../../../web/estompe/src/lib/platform'
import { RefusEnregistrement } from '../../../../web/estompe/src/lib/enregistrement'

interface Destination { id: string; chemin: string }
interface Avancement { id: string; recu: number; total: number | null }
type Appel = <T = void>(cmd: string, args?: InvokeArgs, options?: InvokeOptions) => Promise<T>
type Ecoute = (nom: string, rappel: (a: Avancement) => void) => Promise<() => void>

export function enregistrementWindows(appel: Appel, ecouter: Ecoute): EnregistrementDriver {
  return {
    telephone: false,
    selecteur: true,
    dossier: {
      choisir: () => appel<string | null>('telechargement_choisir_dossier'),
      libelle: (d) => d ?? 'Téléchargements',
    },
    async enregistrer(s, o) {
      const destination = await appel<Destination | null>('telechargement_destination', { nom: s.nom, demander: o.demander, dossier: o.dossier })
      if (!destination) return 'annule'
      const annuler = () => void appel('telechargement_annuler', { id: destination.id }).catch(() => {})
      o.signal.addEventListener('abort', annuler, { once: true })
      let arreter = () => {}
      try {
        if ('blob' in s) {
          o.progression(0, s.blob.size)
          await appel('telechargement_ecrire', new Uint8Array(await s.blob.arrayBuffer()), { headers: { 'x-telechargement': destination.id } })
          o.progression(s.blob.size, s.blob.size)
        } else {
          arreter = await ecouter('telechargement', (a) => { if (a.id === destination.id) o.progression(a.recu, a.total) })
          await appel('telechargement_lancer', { id: destination.id, url: s.url })
        }
        return 'termine'
      } catch (e) {
        if (o.signal.aborted) return 'annule'
        throw new RefusEnregistrement(`${s.nom} n’a pas pu être enregistré : ${e instanceof Error ? e.message : String(e)}`)
      } finally {
        arreter()
        o.signal.removeEventListener('abort', annuler)
      }
    },
  }
}
