import { describe, expect, it } from 'vitest'
import type { OptionsEnregistrement } from '../../../../web/estompe/src/lib/platform'
import { RefusEnregistrement } from '../../../../web/estompe/src/lib/enregistrement'
import { enregistrementWindows } from './enregistrement'

type Appel = { cmd: string; args?: unknown; options?: unknown }

function natif(reponses: Record<string, (args: Record<string, unknown>) => unknown>) {
  const appels: Appel[] = []
  let rappel: ((a: { id: string; recu: number; total: number | null }) => void) | null = null
  let ecoutes = 0
  const pilote = enregistrementWindows(
    (async (cmd: string, args?: unknown, options?: unknown) => {
      appels.push({ cmd, args, options })
      return reponses[cmd]?.((args ?? {}) as Record<string, unknown>)
    }) as Parameters<typeof enregistrementWindows>[0],
    async (_nom, r) => { rappel = r; ecoutes++; return () => { rappel = null; ecoutes-- } },
  )
  return { pilote, appels, emettre: (a: { id: string; recu: number; total: number | null }) => rappel?.(a), ecoutes: () => ecoutes }
}

const options = (o: Partial<OptionsEnregistrement> = {}) => {
  const etapes: [number, number | null][] = []
  return { etapes, o: { demander: true, dossier: null, signal: new AbortController().signal, progression: (r: number, t: number | null) => { etapes.push([r, t]) }, ...o } }
}

describe('enregistrement dans l’app Windows', () => {
  it('demande l’emplacement puis télécharge en Rust en suivant l’avancement', async () => {
    let n: ReturnType<typeof natif>
    n = natif({
      telechargement_destination: () => ({ id: 't1', chemin: 'C:\\Films\\Film.mkv' }),
      telechargement_lancer: () => { n.emettre({ id: 't2', recu: 9, total: 9 }); n.emettre({ id: 't1', recu: 5, total: 10 }) },
    })
    const { o, etapes } = options({ dossier: 'D:\\' })
    expect(await n.pilote.enregistrer({ url: 'https://films.example/f', nom: 'Film.mkv', taille: 10 }, o)).toBe('termine')
    expect(n.appels.map((a) => a.cmd)).toEqual(['telechargement_destination', 'telechargement_lancer'])
    expect(n.appels[0].args).toEqual({ nom: 'Film.mkv', demander: true, dossier: 'D:\\' })
    expect(n.appels[1].args).toEqual({ id: 't1', url: 'https://films.example/f' })
    expect(etapes).toEqual([[5, 10]])
    expect(n.ecoutes()).toBe(0)
  })

  it('ne télécharge rien quand la fenêtre est fermée sans choix', async () => {
    const n = natif({ telechargement_destination: () => null })
    expect(await n.pilote.enregistrer({ url: 'https://films.example/f', nom: 'Film.mkv', taille: null }, options().o)).toBe('annule')
    expect(n.appels.map((a) => a.cmd)).toEqual(['telechargement_destination'])
  })

  it('écrit un fichier local en octets bruts vers la destination réservée', async () => {
    const n = natif({ telechargement_destination: () => ({ id: 't3', chemin: 'C:\\note.md' }) })
    expect(await n.pilote.enregistrer({ blob: new Blob(['abc']), nom: 'note.md' }, options({ demander: false }).o)).toBe('termine')
    const ecrire = n.appels.find((a) => a.cmd === 'telechargement_ecrire')!
    expect(ecrire.args).toBeInstanceOf(Uint8Array)
    expect(ecrire.options).toEqual({ headers: { 'x-telechargement': 't3' } })
  })

  it('transmet l’annulation à Rust', async () => {
    const controle = new AbortController()
    const n = natif({
      telechargement_destination: () => ({ id: 't4', chemin: 'C:\\f' }),
      telechargement_lancer: () => { controle.abort(); throw 'annulé' },
    })
    expect(await n.pilote.enregistrer({ url: 'https://films.example/f', nom: 'f', taille: null }, options({ signal: controle.signal }).o)).toBe('annule')
    expect(n.appels.find((a) => a.cmd === 'telechargement_annuler')?.args).toEqual({ id: 't4' })
  })

  it('rend l’erreur de Rust lisible', async () => {
    const n = natif({ telechargement_destination: () => ({ id: 't5', chemin: 'C:\\f' }), telechargement_lancer: () => { throw 'le serveur répond 404' } })
    const echec = n.pilote.enregistrer({ url: 'https://films.example/f', nom: 'f.mkv', taille: null }, options().o)
    await expect(echec).rejects.toBeInstanceOf(RefusEnregistrement)
    await expect(echec).rejects.toThrow('f.mkv n’a pas pu être enregistré : le serveur répond 404')
  })

  it('propose un dossier par défaut choisi dans Windows', async () => {
    const n = natif({ telechargement_choisir_dossier: () => 'E:\\Téléchargements' })
    expect(await n.pilote.dossier!.choisir()).toBe('E:\\Téléchargements')
    expect(n.pilote.dossier!.libelle(null)).toBe('Téléchargements')
  })
})
