import { afterEach, describe, expect, it, vi } from 'vitest'
import type { OptionsEnregistrement } from '../../src/lib/platform'
import { enregistrementNavigateur, type Ecrivain, type Selecteur } from './enregistrement'

const options = (o: Partial<OptionsEnregistrement> = {}) => {
  const etapes: [number, number | null][] = []
  return { etapes, o: { demander: true, dossier: null, signal: new AbortController().signal, progression: (r: number, t: number | null) => { etapes.push([r, t]) }, ...o } }
}

function fichier() {
  const ecrits: string[] = []
  const etat = { ferme: false, abandonne: false }
  const ecrivain: Ecrivain = {
    async write(d) { ecrits.push(d instanceof Blob ? await d.text() : new TextDecoder().decode(d)) },
    async close() { etat.ferme = true },
    async abort() { etat.abandonne = true },
  }
  const noms: string[] = []
  const selecteur: Selecteur = async ({ suggestedName }) => { noms.push(suggestedName); return { createWritable: async () => ecrivain } }
  return { ecrits, etat, noms, selecteur }
}

const reponse = (morceaux: string[], statut = 200) => new Response(new ReadableStream({
  start(c) { for (const m of morceaux) c.enqueue(new TextEncoder().encode(m)); c.close() },
}), { status: statut, headers: { 'content-length': String(morceaux.join('').length) } })

afterEach(() => vi.restoreAllMocks())

describe('enregistrement dans le navigateur', () => {
  it('ouvre la fenêtre d’enregistrement puis écrit le fichier au fil du téléchargement', async () => {
    const f = fichier()
    const chercher = vi.fn(async () => reponse(['bon', 'jour']))
    const { o, etapes } = options()
    expect(await enregistrementNavigateur(f.selecteur, chercher).enregistrer({ url: 'https://estompe.example/files/1', nom: 'a.txt', taille: null }, o)).toBe('termine')
    expect(f.noms).toEqual(['a.txt'])
    expect(f.ecrits.join('')).toBe('bonjour')
    expect(f.etat.ferme).toBe(true)
    expect(etapes).toEqual([[0, 7], [3, 7], [7, 7]])
    expect(chercher).toHaveBeenCalledWith('https://estompe.example/files/1', expect.objectContaining({ credentials: 'include' }))
  })

  it('ne télécharge rien quand la fenêtre est fermée sans choix', async () => {
    const chercher = vi.fn()
    const selecteur: Selecteur = async () => { throw new DOMException('fermé', 'AbortError') }
    expect(await enregistrementNavigateur(selecteur, chercher).enregistrer({ url: 'https://x.example/f', nom: 'f', taille: null }, options().o)).toBe('annule')
    expect(chercher).not.toHaveBeenCalled()
  })

  it('abandonne le fichier quand le serveur refuse', async () => {
    const f = fichier()
    await expect(enregistrementNavigateur(f.selecteur, async () => reponse(['non'], 403)).enregistrer({ url: 'https://x.example/f', nom: 'f', taille: null }, options().o)).rejects.toThrow('HTTP 403')
    expect(f.etat.abandonne).toBe(true)
    expect(f.etat.ferme).toBe(false)
  })

  it('écrit un fichier local d’un coup', async () => {
    const f = fichier()
    const { o, etapes } = options()
    expect(await enregistrementNavigateur(f.selecteur).enregistrer({ blob: new Blob(['# note']), nom: 'note.md' }, o)).toBe('termine')
    expect(f.ecrits).toEqual(['# note'])
    expect(etapes).toEqual([[0, 6], [6, 6]])
  })

  it('sans fenêtre d’enregistrement, télécharge un petit fichier en suivant l’avancement puis le confie au navigateur', async () => {
    const creer = vi.fn(() => 'blob:local')
    Object.assign(URL, { createObjectURL: creer, revokeObjectURL: () => {} })
    const clic = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {})
    const { o, etapes } = options({ demander: false })
    const pilote = enregistrementNavigateur(undefined, async () => reponse(['abc']))
    expect(pilote.selecteur).toBe(false)
    expect(await pilote.enregistrer({ url: 'https://x.example/f', nom: 'f.txt', taille: 3 }, o)).toBe('termine')
    expect(etapes.at(-1)).toEqual([3, 3])
    expect(creer).toHaveBeenCalledOnce()
    expect(clic).toHaveBeenCalledOnce()
  })

  it('confie directement un gros fichier au navigateur', async () => {
    const clic = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {})
    const chercher = vi.fn()
    expect(await enregistrementNavigateur(undefined, chercher).enregistrer({ url: 'https://x.example/film', nom: 'film.mkv', taille: 4 * 1024 ** 3 }, options({ demander: false }).o)).toBe('confie')
    expect(chercher).not.toHaveBeenCalled()
    expect(clic).toHaveBeenCalledOnce()
  })
})
