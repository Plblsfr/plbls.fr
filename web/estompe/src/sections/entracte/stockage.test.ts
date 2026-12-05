import { describe, expect, it, vi } from 'vitest'
import { RACINE, stockageOpfs, type DossierOpfs, type Ecriture, type FichierOpfs } from './stockage'

function opfs() {
  const fichiers = new Map<string, Uint8Array>()
  const ouvertures: string[] = []
  const fichier = (nom: string): FichierOpfs => ({
    async getFile() {
      const d = fichiers.get(nom)
      if (!d) throw new DOMException('absent', 'NotFoundError')
      return new Blob([d.slice()])
    },
    async createWritable(o) {
      ouvertures.push(nom)
      let data = o?.keepExistingData ? (fichiers.get(nom) ?? new Uint8Array()).slice() : new Uint8Array()
      let pos = 0
      const w: Ecriture = {
        async write(b) {
          const octets = b instanceof Blob ? new Uint8Array(await b.arrayBuffer()) : new Uint8Array(b as ArrayBuffer)
          const suite = new Uint8Array(Math.max(data.length, pos + octets.length))
          suite.set(data)
          suite.set(octets, pos)
          data = suite
          pos += octets.length
        },
        async seek(n) { pos = n },
        async truncate(n) { data = data.slice(0, n) },
        async close() { fichiers.set(nom, data) },
      }
      return w
    },
  })
  const dossier: DossierOpfs = {
    async getDirectoryHandle() { return dossier },
    async getFileHandle(nom, o) {
      if (!fichiers.has(nom)) {
        if (!o?.create) throw new DOMException('absent', 'NotFoundError')
        fichiers.set(nom, new Uint8Array())
      }
      return fichier(nom)
    },
    async removeEntry(nom) { fichiers.delete(nom) },
  }
  return { fichiers, ouvertures, racine: async () => dossier }
}

const reponse = (status: number, morceaux: number[][]) => new Response(new ReadableStream({
  start(c) { for (const m of morceaux) c.enqueue(new Uint8Array(m)); c.close() },
}), { status })

const attendreFin = async (s: ReturnType<typeof stockageOpfs>, cle: string) => {
  await vi.waitFor(async () => expect((await s.etat(cle))?.enCours).toBe(false))
  return s.etat(cle)
}

describe('stockage hors ligne (OPFS)', () => {
  it('télécharge par morceaux et reprend un fichier partiel par une requête Range', async () => {
    const o = opfs()
    o.fichiers.set('f.mp4', new Uint8Array([1, 2]))
    const telecharger = vi.fn(async () => reponse(206, [[3, 4], [5]]))
    const s = stockageOpfs(o.racine, telecharger, 2)
    s.demarrer('f.mp4', 'https://x/download/j', 5)
    expect((await s.etat('f.mp4'))?.enCours).toBe(true)
    const fin = await attendreFin(s, 'f.mp4')
    expect(telecharger).toHaveBeenCalledWith('https://x/download/j', 2, expect.any(AbortSignal))
    expect([...o.fichiers.get('f.mp4')!]).toEqual([1, 2, 3, 4, 5])
    expect(fin).toEqual({ recu: 5, taille: null, enCours: false, erreur: null })
    expect(o.ouvertures.filter((n) => n === 'f.mp4').length).toBeGreaterThan(1)
    expect(RACINE).toBe('entracte-hors-ligne')
  })

  it('repart de zéro quand le serveur ignore la plage', async () => {
    const o = opfs()
    o.fichiers.set('f.mp4', new Uint8Array([9, 9, 9]))
    const s = stockageOpfs(o.racine, async () => reponse(200, [[1, 2, 3, 4]]))
    s.demarrer('f.mp4', 'u', 4)
    await attendreFin(s, 'f.mp4')
    expect([...o.fichiers.get('f.mp4')!]).toEqual([1, 2, 3, 4])
  })

  it('garde le statut HTTP d’un refus et ne relance pas un fichier complet', async () => {
    const o = opfs()
    const telecharger = vi.fn(async () => new Response(null, { status: 401 }))
    const s = stockageOpfs(o.racine, telecharger)
    s.demarrer('f.mp4', 'u', 4)
    expect((await attendreFin(s, 'f.mp4'))?.erreur).toBe('HTTP 401')
    o.fichiers.set('g.mp4', new Uint8Array([1, 2, 3, 4]))
    s.demarrer('g.mp4', 'u', 4)
    expect((await attendreFin(s, 'g.mp4'))?.recu).toBe(4)
    expect(telecharger).toHaveBeenCalledTimes(1)
  })

  it('retire un fichier, même pendant son téléchargement, et lit ou écrit les petits fichiers', async () => {
    const o = opfs()
    let lacher: () => void = () => {}
    const s = stockageOpfs(o.racine, (_u, _d, signal) => new Promise((_, rejeter) => { lacher = () => rejeter(new Error('stop')); signal.addEventListener('abort', lacher) }))
    s.demarrer('f.mp4', 'u', 4)
    await vi.waitFor(() => expect(o.fichiers.has('f.mp4')).toBe(true))
    await s.retirer('f.mp4')
    expect(o.fichiers.has('f.mp4')).toBe(false)
    expect(await s.etat('f.mp4')).toBeNull()
    await s.ecrire('st.vtt', new Blob(['WEBVTT']))
    expect(await (await s.lire('st.vtt'))?.text()).toBe('WEBVTT')
    expect(await s.lire('absent')).toBeNull()
  })
})
