import { describe, expect, it } from 'vitest'
import { fichierZip, messagesOpenAi, natureFichier, nomLisible, nouvelleConversation, pinValide, projecteurPar, quantification, resumer, taille, texteDocx, titreDepuis, INDEX_VIDE, type Modele } from './ia'

const deflate = async (o: Uint8Array) => new Uint8Array(await new Response(new Response(o.slice()).body?.pipeThrough(new CompressionStream('deflate-raw'))).arrayBuffer())

function bloc(taille: number, champs: [number, number, 16 | 32][]): Uint8Array {
  const b = new Uint8Array(taille)
  const v = new DataView(b.buffer)
  for (const [pos, val, bits] of champs) if (bits === 16) v.setUint16(pos, val, true); else v.setUint32(pos, val, true)
  return b
}

async function zip(fichiers: Record<string, string>, compresser: boolean): Promise<Uint8Array> {
  const parts: Uint8Array[] = []
  const central: Uint8Array[] = []
  let decalage = 0
  for (const [nom, texte] of Object.entries(fichiers)) {
    const brut = new TextEncoder().encode(texte)
    const donnees = compresser ? await deflate(brut) : brut
    const n = new TextEncoder().encode(nom)
    const methode = compresser ? 8 : 0
    parts.push(bloc(30, [[0, 0x04034b50, 32], [8, methode, 16], [18, donnees.length, 32], [22, brut.length, 32], [26, n.length, 16]]), n, donnees)
    central.push(bloc(46, [[0, 0x02014b50, 32], [10, methode, 16], [20, donnees.length, 32], [24, brut.length, 32], [28, n.length, 16], [42, decalage, 32]]), n)
    decalage += 30 + n.length + donnees.length
  }
  const tailleCentral = central.reduce((t, b) => t + b.length, 0)
  const tout = [...parts, ...central, bloc(22, [[0, 0x06054b50, 32], [10, Object.keys(fichiers).length, 16], [12, tailleCentral, 32], [16, decalage, 32]])]
  const sortie = new Uint8Array(tout.reduce((t, b) => t + b.length, 0))
  let p = 0
  for (const b of tout) { sortie.set(b, p); p += b.length }
  return sortie
}

describe('IA locale', () => {
  it('reconnaît les fichiers joints', () => {
    expect(natureFichier('photo.JPG', '')).toBe('image')
    expect(natureFichier('x', 'image/png')).toBe('image')
    expect(natureFichier('rapport.pdf', '')).toBe('pdf')
    expect(natureFichier('lettre.docx', '')).toBe('docx')
    expect(natureFichier('main.rs', '')).toBe('texte')
    expect(natureFichier('notes', 'text/plain')).toBe('texte')
    expect(natureFichier('film.mkv', 'video/x-matroska')).toBeNull()
  })

  it('code PIN de 6 à 12 chiffres', () => {
    expect(pinValide('123456')).toBe(true)
    expect(pinValide('12345')).toBe(false)
    expect(pinValide('12345a')).toBe(false)
    expect(pinValide('1234567890123')).toBe(false)
  })

  it('construit les messages pour le moteur, fichiers et images compris', () => {
    const c = nouvelleConversation('m.gguf')
    c.systeme = ' Sois bref. '
    c.messages = [
      { role: 'user', texte: 'Résume', pieces: [{ nom: 'a.txt', genre: 'texte', contenu: 'bonjour' }, { nom: 'i.png', genre: 'image', contenu: 'data:image/jpeg;base64,AA' }] },
      { role: 'assistant', texte: '', erreur: 'moteur arrêté' },
      { role: 'assistant', texte: 'Salut' },
    ]
    expect(messagesOpenAi(c)).toEqual([
      { role: 'system', content: 'Sois bref.' },
      { role: 'user', content: [{ type: 'text', text: 'Résume\n\nFichier « a.txt » :\n```\nbonjour\n```' }, { type: 'image_url', image_url: { url: 'data:image/jpeg;base64,AA' } }] },
      { role: 'assistant', content: 'Salut' },
    ])
  })

  it('associe le projecteur du même dépôt', () => {
    const m = (fichier: string, projecteur = false): Modele => ({ genre: 'texte', fichier, taille: 1, projecteur })
    const modeles = [m('o__d--m-Q4.gguf'), m('o__d--mmproj-F16.gguf', true), m('import--mmproj.gguf', true)]
    expect(projecteurPar('o__d--m-Q4.gguf', modeles)).toBe('o__d--mmproj-F16.gguf')
    expect(projecteurPar('import--x.gguf', modeles)).toBeNull()
    expect(projecteurPar('autre__d--x.gguf', modeles)).toBeNull()
  })

  it('lit la quantification dans le nom du fichier', () => {
    expect(quantification('unsloth__gemma-3-12b-it-GGUF--gemma-3-12b-it-Q5_K_M.gguf')).toBe('Q5_K_M')
    expect(quantification('org__d--Qwen3-8B-UD-IQ4_XS.gguf')).toBe('IQ4_XS')
    expect(quantification('import--modele-f16.gguf')).toBe('F16')
    expect(quantification('import--mon-modele.gguf')).toBeNull()
  })

  it('noms, titres, tailles et index', () => {
    expect(nomLisible('ggml-org__gemma--gemma-Q4_K_M.gguf')).toBe('gemma-Q4_K_M (ggml-org/gemma)')
    expect(nomLisible('import--mon modele.gguf')).toBe('mon modele')
    expect(titreDepuis('  une   question\n courte ')).toBe('une question courte')
    expect(titreDepuis('x'.repeat(80))).toHaveLength(58)
    expect(taille(1536)).toBe('2 Ko')
    expect(taille(5 * 1024 ** 3)).toBe('5 Go')
    const a = { ...nouvelleConversation('m'), id: 'a', maj: 1 }
    const b = { ...nouvelleConversation('m'), id: 'b', maj: 2 }
    const index = resumer(resumer(INDEX_VIDE, a), b)
    expect(index.conversations.map((c) => c.id)).toEqual(['b', 'a'])
    expect(resumer(index, { ...a, maj: 3, titre: 'Renommée' }).conversations[0]).toEqual({ id: 'a', titre: 'Renommée', maj: 3 })
  })

  it('lit le texte d’un document Word', async () => {
    const xml = '<w:document><w:body><w:p><w:r><w:t>Bonjour &amp; bienvenue</w:t></w:r></w:p><w:p><w:r><w:t>Ligne</w:t><w:tab/><w:t>2</w:t></w:r></w:p></w:body></w:document>'
    for (const compresser of [false, true]) {
      const octets = await zip({ '[Content_Types].xml': '<Types/>', 'word/document.xml': xml }, compresser)
      const lu = await fichierZip(octets, 'word/document.xml')
      expect(texteDocx(new TextDecoder().decode(lu ?? new Uint8Array()))).toBe('Bonjour & bienvenue\nLigne\t2')
    }
    expect(await fichierZip(new Uint8Array([1, 2, 3]), 'word/document.xml')).toBeNull()
    expect(await fichierZip(await zip({ 'a.txt': 'x' }, false), 'word/document.xml')).toBeNull()
  })
})
