import { describe, expect, it, vi } from 'vitest'
import type { OptionsEnregistrement } from '../../../../web/estompe/src/lib/platform'
import { enregistrementAndroid, libelleDossier, type EvenementTelechargement, type PontTelechargement } from './telechargements'

function pont(reponse: (json: Record<string, unknown>) => string = () => '') {
  const cible: { __estompeTelechargement?: (json: string) => void } = {}
  const demandes: Record<string, unknown>[] = []
  const annulations: string[] = []
  const dossiers: string[] = []
  const natif: PontTelechargement = {
    telechargementDemarrer: (json) => { const d = JSON.parse(json); demandes.push(d); return reponse(d) },
    telechargementAnnuler: (id) => { annulations.push(id) },
    telechargementChoisirDossier: (id) => { dossiers.push(id) },
  }
  const emettre = (e: EvenementTelechargement) => cible.__estompeTelechargement?.(JSON.stringify(e))
  return { pilote: enregistrementAndroid(() => natif, cible), demandes, annulations, dossiers, emettre }
}

const options = (o: Partial<OptionsEnregistrement> = {}) => {
  const etapes: [number, number | null][] = []
  return { etapes, o: { demander: false, dossier: null, signal: new AbortController().signal, progression: (r: number, t: number | null) => { etapes.push([r, t]) }, ...o } }
}

const attendre = (liste: unknown[], n: number) => vi.waitFor(() => expect(liste).toHaveLength(n))

describe('enregistrement dans l’app Android', () => {
  it('est un téléphone : par défaut, enregistre sans demander où', () => {
    expect(pont().pilote.telephone).toBe(true)
  })

  it('confie la demande au natif puis suit ses évènements', async () => {
    const p = pont()
    const { o, etapes } = options({ demander: true, dossier: 'content://tree' })
    const fin = p.pilote.enregistrer({ url: 'https://films.example/f', nom: 'Film.mkv', taille: 10 }, o)
    await attendre(p.demandes, 1)
    const d = p.demandes[0]
    expect(d).toMatchObject({ nom: 'Film.mkv', url: 'https://films.example/f', donnees: '', demander: true, dossier: 'content://tree' })
    p.emettre({ id: 'autre', etat: 'termine' })
    p.emettre({ id: d.id as string, etat: 'progression', recu: 4, total: 10 })
    p.emettre({ id: d.id as string, etat: 'termine', recu: 10 })
    expect(await fin).toBe('termine')
    expect(etapes).toEqual([[4, 10]])
  })

  it('envoie un fichier local en base64', async () => {
    const p = pont()
    const fin = p.pilote.enregistrer({ blob: new Blob(['bonjour'], { type: 'text/plain' }), nom: 'note.txt' }, options().o)
    await attendre(p.demandes, 1)
    expect(p.demandes[0]).toMatchObject({ donnees: btoa('bonjour'), mime: 'text/plain', url: '' })
    p.emettre({ id: p.demandes[0].id as string, etat: 'termine' })
    expect(await fin).toBe('termine')
  })

  it('rend le refus immédiat du natif (permission, lien invalide)', async () => {
    const p = pont(() => 'Autorise l’accès au stockage, puis relance le téléchargement.')
    await expect(p.pilote.enregistrer({ url: 'https://films.example/f', nom: 'f', taille: null }, options().o)).rejects.toThrow('Autorise l’accès au stockage')
  })

  it('transmet l’annulation et rend l’erreur du natif', async () => {
    const p = pont()
    const controle = new AbortController()
    const fin = p.pilote.enregistrer({ url: 'https://films.example/f', nom: 'f', taille: null }, options({ signal: controle.signal }).o)
    await attendre(p.demandes, 1)
    controle.abort()
    const id = p.demandes[0].id as string
    expect(p.annulations).toEqual([id])
    p.emettre({ id, etat: 'annule' })
    expect(await fin).toBe('annule')
    const echec = p.pilote.enregistrer({ url: 'https://films.example/g', nom: 'g', taille: null }, options().o)
    await attendre(p.demandes, 2)
    p.emettre({ id: p.demandes[1].id as string, etat: 'erreur', message: 'g n’a pas pu être enregistré : le serveur répond 404' })
    await expect(echec).rejects.toThrow('le serveur répond 404')
  })

  it('choisit un dossier par défaut', async () => {
    const p = pont()
    const choix = p.pilote.dossier!.choisir()
    await attendre(p.dossiers, 1)
    p.emettre({ id: p.dossiers[0], etat: 'dossier', dossier: 'content://com.android.externalstorage.documents/tree/primary%3ADownload%2FEstompe' })
    expect(await choix).toBe('content://com.android.externalstorage.documents/tree/primary%3ADownload%2FEstompe')
  })

  it('nomme le dossier choisi', () => {
    expect(libelleDossier(null)).toBe('Téléchargements')
    expect(libelleDossier('content://com.android.externalstorage.documents/tree/primary%3ADownload%2FEstompe')).toBe('Download/Estompe')
    expect(libelleDossier('content://com.android.externalstorage.documents/tree/primary%3A')).toBe('Stockage interne')
    expect(libelleDossier('content://com.android.externalstorage.documents/tree/1A2B-3C4D%3AFilms')).toBe('1A2B-3C4D/Films')
  })

  it('demande une mise à jour quand l’app est trop ancienne', async () => {
    await expect(enregistrementAndroid(() => undefined, {}).enregistrer({ url: 'https://films.example/f', nom: 'f', taille: null }, options().o)).rejects.toThrow(/mets-la à jour/)
  })
})
