import { describe, expect, it, vi } from 'vitest'
import { absolue, ANCIEN_DOSSIER, ANCIENNES_CLES, extension, oublierHorsLigne, taille } from './telechargements'

const memoire = (cles: Record<string, string>) => {
  const m = new Map(Object.entries(cles))
  return { getItem: (k: string) => m.get(k) ?? null, removeItem: (k: string) => void m.delete(k), m }
}

describe('téléchargements du fichier original', () => {
  it('affiche la taille en Mo puis en Go', () => {
    expect(taille(null)).toBe('')
    expect(taille(-1)).toBe('')
    expect(taille(10)).toBe('1 Mo')
    expect(taille(500 * 1024 ** 2)).toBe('500 Mo')
    expect(taille(4.25 * 1024 ** 3)).toBe('4,3 Go')
  })

  it('lit l’extension d’origine du nom proposé', () => {
    expect(extension('Film A (2020).mkv')).toBe('MKV')
    expect(extension('Série - S01E02 - Pilote.mp4')).toBe('MP4')
    expect(extension('Sans extension')).toBe('')
    expect(extension('.cache')).toBe('')
  })

  it('complète un lien relatif avec l’adresse d’Entracte', () => {
    expect(absolue('/download/j', 'https://films.example')).toBe('https://films.example/download/j')
    expect(absolue('https://autre.example/download/j', 'https://films.example')).toBe('https://autre.example/download/j')
  })

  it('efface une seule fois les anciens téléchargements hors ligne de l’appareil', async () => {
    const store = memoire({ 'entracte.telechargements': '[]', 'entracte.telechargements.qualite': '720p', autre: 'garde' })
    const removeEntry = vi.fn(async () => {})
    await oublierHorsLigne(store, async () => ({ removeEntry }))
    expect(removeEntry).toHaveBeenCalledWith(ANCIEN_DOSSIER, { recursive: true })
    expect(ANCIENNES_CLES.map((c) => store.getItem(c))).toEqual([null, null])
    expect(store.getItem('autre')).toBe('garde')
    await oublierHorsLigne(store, async () => ({ removeEntry }))
    expect(removeEntry).toHaveBeenCalledTimes(1)
  })

  it('termine même si le stockage privé refuse la suppression', async () => {
    const store = memoire({ 'entracte.telechargements': '[]' })
    await oublierHorsLigne(store, async () => ({ removeEntry: async () => { throw new Error('refus') } }))
    await oublierHorsLigne(store, async () => { throw new Error('indisponible') })
    expect(store.getItem('entracte.telechargements')).toBeNull()
  })
})
