import { afterEach, describe, expect, it, vi } from 'vitest'
import { platform as web } from '@platform'
import { setPlatform, type EnregistrementDriver, type OptionsEnregistrement, type SourceEnregistrement } from './platform'
import { prefs } from './prefs.svelte'
import { notify } from './ui'
import { RefusEnregistrement } from './enregistrement'
import { demanderEmplacement, dureeLisible, lisser, telecharger, telechargements, tempsRestant } from './telechargements.svelte'

const pilote = (o: Partial<EnregistrementDriver> = {}): EnregistrementDriver => ({ telephone: false, selecteur: true, enregistrer: async () => 'termine', ...o })

afterEach(() => {
  setPlatform(web)
  prefs.telechargementDemander = null
  prefs.telechargementDossier = null
  vi.restoreAllMocks()
})

describe('durée et temps restant', () => {
  it('écrit une durée lisible', () => {
    expect(dureeLisible(200)).toBe('moins d’une seconde')
    expect(dureeLisible(12_400)).toBe('12 s')
    expect(dureeLisible(65_000)).toBe('1 min 05 s')
    expect(dureeLisible(180_000)).toBe('3 min')
    expect(dureeLisible(3_720_000)).toBe('1 h 02 min')
    expect(dureeLisible(7_200_000)).toBe('2 h')
  })

  it('estime le temps restant d’après le débit', () => {
    expect(tempsRestant({ recu: 25, total: 100, debit: 25 })).toBe(3000)
    expect(tempsRestant({ recu: 25, total: null, debit: 25 })).toBeNull()
    expect(tempsRestant({ recu: 0, total: 100, debit: 0 })).toBeNull()
    expect(lisser(0, 10)).toBe(10)
    expect(lisser(10, 20)).toBe(13)
  })
})

describe('emplacement demandé', () => {
  it('demande sur ordinateur, pas sur téléphone, sauf réglage contraire', () => {
    expect(demanderEmplacement(pilote())).toBe(true)
    expect(demanderEmplacement(pilote({ telephone: true }))).toBe(false)
    prefs.telechargementDemander = true
    expect(demanderEmplacement(pilote({ telephone: true }))).toBe(true)
    prefs.telechargementDemander = false
    expect(demanderEmplacement(pilote())).toBe(false)
  })

  it('ne demande jamais quand la plateforme ne sait pas ouvrir la fenêtre', () => {
    prefs.telechargementDemander = true
    expect(demanderEmplacement(pilote({ selecteur: false }))).toBe(false)
  })
})

describe('téléchargement', () => {
  it('suit l’avancement puis annonce la durée du téléchargement', async () => {
    let maintenant = 1000
    const vus: { recu: number; total: number | null; debit: number }[] = []
    const ok = vi.spyOn(notify, 'ok').mockImplementation(() => {})
    let options: OptionsEnregistrement | undefined
    setPlatform({ ...web, enregistrement: pilote({
      dossier: { choisir: async () => null, libelle: () => '' },
      async enregistrer(_s, o) {
        options = o
        o.progression(0, 100)
        maintenant += 1000
        o.progression(40, 100)
        const [t] = telechargements.liste
        vus.push({ recu: t.recu, total: t.total, debit: t.debit })
        maintenant += 1500
        o.progression(100, 100)
        return 'termine'
      },
    }) })
    prefs.telechargementDossier = 'D:\\Films'
    expect(await telecharger({ url: 'https://films.example/f', nom: 'Film.mkv', taille: 100 }, () => maintenant)).toBe('termine')
    expect(vus).toEqual([{ recu: 40, total: 100, debit: 40 }])
    expect(options).toMatchObject({ demander: true, dossier: 'D:\\Films' })
    expect(ok).toHaveBeenCalledWith('Film.mkv téléchargé en 3 s')
    expect(telechargements.liste).toEqual([])
  })

  it('ne transmet pas de dossier à une plateforme qui n’en gère pas', async () => {
    let recu: SourceEnregistrement | undefined
    let options: OptionsEnregistrement | undefined
    vi.spyOn(notify, 'info').mockImplementation(() => {})
    setPlatform({ ...web, enregistrement: pilote({ selecteur: false, async enregistrer(s, o) { recu = s; options = o; return 'confie' } }) })
    prefs.telechargementDossier = '/ailleurs'
    expect(await telecharger({ url: async () => 'https://estompe.example/files/1?download=1', nom: 'a.pdf' })).toBe('confie')
    expect(recu).toEqual({ url: 'https://estompe.example/files/1?download=1', nom: 'a.pdf', taille: null })
    expect(options).toMatchObject({ demander: false, dossier: null })
  })

  it('annule à la demande', async () => {
    const info = vi.spyOn(notify, 'info').mockImplementation(() => {})
    setPlatform({ ...web, enregistrement: pilote({
      enregistrer: (_s, o) => new Promise((_, reject) => {
        o.signal.addEventListener('abort', () => reject(new DOMException('annulé', 'AbortError')))
        o.progression(0, null)
        telechargements.liste[0].annuler()
      }),
    }) })
    expect(await telecharger({ url: 'https://films.example/f', nom: 'Film.mkv' })).toBe('annule')
    expect(info).toHaveBeenCalledWith('Téléchargement de Film.mkv annulé')
    expect(telechargements.liste).toEqual([])
  })

  it('ne dit rien quand la fenêtre d’enregistrement est fermée sans choix', async () => {
    const info = vi.spyOn(notify, 'info').mockImplementation(() => {})
    const ok = vi.spyOn(notify, 'ok').mockImplementation(() => {})
    setPlatform({ ...web, enregistrement: pilote({ enregistrer: async () => 'annule' }) })
    expect(await telecharger({ blob: new Blob(['x']), nom: 'note.md' })).toBe('annule')
    expect(info).not.toHaveBeenCalled()
    expect(ok).not.toHaveBeenCalled()
  })

  it('affiche le refus rédigé par la plateforme', async () => {
    const fail = vi.spyOn(notify, 'fail').mockImplementation(() => {})
    setPlatform({ ...web, enregistrement: pilote({ enregistrer: async () => { throw new RefusEnregistrement('Autorise l’accès au stockage.') } }) })
    expect(await telecharger({ blob: new Blob(['x']), nom: 'note.md' })).toBeNull()
    expect(fail).toHaveBeenCalledWith('Autorise l’accès au stockage.')
  })

  it('annonce un fichier local enregistré, sans durée', async () => {
    const ok = vi.spyOn(notify, 'ok').mockImplementation(() => {})
    setPlatform({ ...web, enregistrement: pilote({ async enregistrer(_s, o) { o.progression(1, 1); return 'termine' } }) })
    await telecharger({ blob: new Blob(['x']), nom: 'journal.log' })
    expect(ok).toHaveBeenCalledWith('journal.log enregistré')
  })
})
