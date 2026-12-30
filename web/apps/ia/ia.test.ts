import { describe, expect, it } from 'vitest'
import { renderDocument } from '../estompe/lib/markdown'
import { appelEcrit, aResumer, consigneBase, jetonsEstimes, messagesResume, MESSAGES_GARDES, repetition, cheminsParties, conseilPour, corpsEchantillonnage, reglagesModele, ECHANTILLONNAGE_VIDE, fichierZip, messagesOpenAi, outilImage, outilWeb, CONSIGNE_OUTIL, CONSIGNE_WEB, citer, lireRequeteWeb, lireOutil, texteRecherche, natureFichier, nomLisible, nouvelleConversation, pinValide, projecteurPar, quantification, resumer, tempsParJeton, roleImage, familleImage, usageModele, baseImage, loraCompatible, estModeleSvg, extraireSvg, messagesSvg, lireAppel, appelDansTexte, dimensionsSource, sourcesConversation, taille, texteDocx, titreDepuis, INDEX_VIDE, CONSIGNE_VIDEO, CHOIX_OUTILS, outilVideo, FAMILLES_VIDEO, familleVideo, imagesVideo, roleVideo, tailleFamille, lignesRessources, productions, memoireContexte, placeMemoire, estimerModele, etalonnage, DEBITS, avisMemoire, chercher, direErreur, etatInterrompu, iaConseillee, motsDiscussion, nomParmi, precision, trierPieces, type Modele, type Piece } from './ia'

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
    expect(nomLisible('ggml-org__gemma--gemma-Q4_K_M.gguf')).toBe('Gemma')
    expect(nomLisible('import--mon modele.gguf')).toBe('Mon Modele')
    expect(nomLisible('strata:qwen4-35b-a3b/Compact')).toBe('Qwen4 35B A3B Compact (Strata)')
    expect(nomLisible('strata:fichier/unsloth__Qwen3.6-35B-A3B-GGUF--Qwen3.6-35B-A3B-UD-Q4_K_XL.gguf')).toBe('Qwen3.6 35B A3B (Strata)')
    expect(nomLisible('unsloth__Qwen3-8B-GGUF--Qwen3-8B-Q4_K_M.gguf')).toBe('Qwen3 8B')
    expect(nomLisible('unsloth__gemma-3-12b-it-GGUF--gemma-3-12b-it-Q4_K_M.gguf')).toBe('Gemma 3 12B')
    expect(nomLisible('unsloth__gemma-3-12b-it-GGUF--mmproj-F16.gguf')).toBe('Lecture des photos pour Gemma 3 12B')
    expect(nomLisible('unsloth__Z-Image-Turbo-GGUF--z-image-turbo-Q4_K_M.gguf')).toBe('Z-Image Turbo')
    expect(usageModele('texte', 'strata:qwen/Q2_0')).toMatch(/Strata/)
    expect(titreDepuis('  une   question\n courte ')).toBe('une question courte')
    expect(titreDepuis('x'.repeat(80))).toHaveLength(58)
    expect(taille(1536)).toBe('2 Ko')
    expect(taille(5 * 1024 ** 3)).toBe('5 Go')
    const a = { ...nouvelleConversation('m'), id: 'a', maj: 1 }
    const b = { ...nouvelleConversation('m'), id: 'b', maj: 2 }
    const index = resumer(resumer(INDEX_VIDE, a), b)
    expect(index.conversations.map((c) => c.id)).toEqual(['b', 'a'])
    expect(resumer(index, { ...a, maj: 3, titre: 'Renommée' }).conversations[0]).toEqual({ id: 'a', titre: 'Renommée', maj: 3, recherche: '' })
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

describe('composants des modèles d’images', () => {
  it('reconnaît le VAE, l’encodeur et le modèle', () => {
    expect(roleImage('Comfy-Org__Z-Image-Turbo--ae.safetensors')).toBe('vae')
    expect(roleImage('import--sdxl_vae.safetensors')).toBe('vae')
    expect(roleImage('unsloth__Qwen3-4B-Instruct-2507-GGUF--Qwen3-4B-Instruct-2507-Q4_K_M.gguf')).toBe('encodeur')
    expect(roleImage('unsloth__Z-Image-Turbo-GGUF--z-image-turbo-Q8_0.gguf')).toBe('modele')
    expect(roleImage('import--qwen-image-Q4_K_M.gguf')).toBe('modele')
    expect(roleImage('import--aesthetic-v1.safetensors')).toBe('modele')
  })

  it('range chaque modèle dans sa famille', () => {
    expect(familleImage('lesliemore__z-image-turbo-nsfw-v2-GGUF--z_image_nsfw_v2-Q8_0.gguf').nom).toBe('Z-Image')
    expect(familleImage('QuantStack__Qwen-Image-Edit-2509-GGUF--Qwen-Image-Edit-2509-Q4_K_M.gguf')).toMatchObject({ nom: 'Qwen-Image-Edit', retouche: true })
    expect(familleImage('import--sd_xl_base_1.0.safetensors').composants).toEqual([])
    expect(roleImage('unsloth__Qwen2.5-VL-7B-Instruct-GGUF--mmproj-F16.gguf')).toBe('vision')
    expect(roleImage('Comfy-Org__Qwen-Image_ComfyUI--qwen_image_vae.safetensors')).toBe('vae')
  })

  it('dit à quoi sert un fichier avant de le télécharger', () => {
    expect(usageModele('images', 'QuantStack__Qwen-Image-Edit-2509-GGUF--Qwen-Image-Edit-2509-Q4_K_M.gguf')).toMatch(/^Retouche d’images .* demande aussi : VAE de Qwen-Image, Encodeur Qwen2.5-VL-7B, Vision/)
    expect(usageModele('images', 'unsloth__Z-Image-Turbo-GGUF--z-image-turbo-Q8_0.gguf')).toMatch(/^Création d’images/)
    expect(usageModele('images', 'Comfy-Org__Z-Image-Turbo--ae.safetensors')).toBe('Composant : VAE pour Z-Image')
    expect(usageModele('images', 'Comfy-Org__Qwen-Image_ComfyUI--qwen_image_vae.safetensors')).toBe('Composant : VAE pour Qwen-Image-Edit')
    expect(usageModele('images', 'unsloth__Qwen2.5-VL-7B-Instruct-GGUF--mmproj-F16.gguf')).toBe('Composant : vision (mmproj) pour Qwen-Image-Edit')
    expect(usageModele('images', 'import--random_vae.safetensors')).toBe('Composant : VAE, ne sert pas seul')
    expect(usageModele('texte', 'unsloth__gemma-3-12b-it-GGUF--mmproj-F16.gguf')).toMatch(/^Projecteur/)
  })
})

describe('images dans la discussion', () => {
  it('lit les arguments de l’outil creer_image', () => {
    expect(lireAppel('{"invite":" a cat ","modifier":true}')).toEqual({ invite: 'a cat', negatif: '', modifier: true })
    expect(lireAppel('{"invite":""}')).toBeNull()
    expect(lireAppel('{"invite":"a ca')).toBeNull()
  })

  it('ramène une image source à 1024 px de côté, multiple de 64', () => {
    expect(dimensionsSource(1536, 1024)).toEqual({ largeur: 1024, hauteur: 704 })
    expect(dimensionsSource(500, 500)).toEqual({ largeur: 1024, hauteur: 1024 })
    expect(dimensionsSource(4000, 100)).toEqual({ largeur: 1024, hauteur: 64 })
  })

  it('prend les images jointes, sinon la dernière image pour une retouche', () => {
    const c = nouvelleConversation('m')
    const img = { nom: 'a.png', genre: 'image' as const, contenu: 'data:a' }
    c.messages = [{ role: 'user', texte: 'x', pieces: [img] }, { role: 'assistant', texte: '', images: [{ nom: 'image-1', invite: 'chat' }] }, { role: 'user', texte: 'plus rouge' }]
    expect(sourcesConversation(c, false)).toEqual({ pieces: [], noms: [] })
    expect(sourcesConversation(c, true)).toEqual({ pieces: [], noms: ['image-1'] })
    c.messages.push({ role: 'assistant', texte: '' }, { role: 'user', texte: 'celle-ci', pieces: [img] })
    expect(sourcesConversation(c, false)).toEqual({ pieces: ['data:a'], noms: [] })
    c.messages = [{ role: 'user', texte: 'x', pieces: [img] }, { role: 'user', texte: 'retouche' }]
    expect(sourcesConversation(c, true)).toEqual({ pieces: ['data:a'], noms: [] })
  })

  it('signale au modèle les images créées', () => {
    const c = nouvelleConversation('m')
    c.messages = [{ role: 'assistant', texte: '', images: [{ nom: 'n', invite: 'a cat' }] }]
    expect(messagesOpenAi(c)).toEqual([{ role: 'assistant', content: '[Image créée : a cat]' }])
  })
})

describe('appel d’outil écrit en texte', () => {
  it('reconnaît les formats inventés par les modèles sans outils natifs', () => {
    const texte = 'Voici :\n```json\n{\n"action": "creer_image",\n"action_input": "{ \\"invite\\": \\"A wolf in the snow.\\" }",\n"thought": "ok"\n}\n```'
    expect(appelDansTexte(texte)).toEqual({ appel: '{"invite":"A wolf in the snow."}', reste: 'Voici :' })
    expect(lireAppel(appelDansTexte('{"name":"creer_image","arguments":{"invite":"a cat","modifier":true}}')?.appel ?? '')).toEqual({ invite: 'a cat', negatif: '', modifier: true })
  })

  it('se rabat sur une lecture tolérante d’un JSON mal formé', () => {
    expect(appelDansTexte('{ "action": "creer_image", "action_input": "{ "invite": "A wolf, ravens." }" }')?.appel).toBe('{"invite":"A wolf, ravens."}')
  })

  it('ignore une réponse sans appel', () => {
    expect(appelDansTexte('Voici du code : {"a": 1}')).toBeNull()
    expect(appelDansTexte('creer_image ne sert pas ici')).toBeNull()
  })
})

describe('temps par jeton', () => {
  it('se déduit de la vitesse', () => {
    expect(tempsParJeton(40)).toBe(25)
    expect(tempsParJeton(0)).toBeNull()
  })
})

describe('historique avec outils', () => {
  it('présente les images créées comme des appels d’outil, avec la consigne', () => {
    const c = nouvelleConversation('m')
    c.messages = [{ role: 'user', texte: 'un chat' }, { role: 'assistant', texte: '', images: [{ nom: 'n', invite: 'a cat' }] }]
    expect(messagesOpenAi(c, { creation: true, retouche: true })).toEqual([
      { role: 'system', content: CONSIGNE_OUTIL },
      { role: 'user', content: 'un chat' },
      { role: 'assistant', content: '', tool_calls: [{ id: 'appel-1-0', type: 'function', function: { name: 'creer_image', arguments: '{"invite":"a cat"}' } }] },
      { role: 'tool', tool_call_id: 'appel-1-0', content: 'Image créée et affichée à l’utilisateur.' },
    ])
  })
})

describe('recherche sur internet', () => {
  const recherche = { requete: 'météo paris', resultats: [{ titre: 'Météo', url: 'https://meteo.example/paris', extrait: 'Soleil' }] }
  const lue = { requete: 'pluie', resultats: [{ titre: 'A', url: 'https://a.example', extrait: 'court', contenu: 'Texte de la page' }, { titre: 'B', url: 'https://b.example', extrait: 'b' }] }

  it('rejoue les recherches comme des appels d’outil avant la réponse', () => {
    const c = nouvelleConversation('m')
    c.messages = [{ role: 'user', texte: 'il fait beau ?' }, { role: 'assistant', texte: 'Oui.', recherches: [recherche, lue, { requete: 'x', resultats: [], echec: 'refusé' }] }]
    expect(messagesOpenAi(c, { web: true })).toEqual([
      { role: 'system', content: CONSIGNE_WEB },
      { role: 'user', content: 'il fait beau ?' },
      { role: 'assistant', content: '', tool_calls: [
        { id: 'web-1-0', type: 'function', function: { name: 'rechercher_web', arguments: '{"requete":"météo paris"}' } },
        { id: 'web-1-1', type: 'function', function: { name: 'rechercher_web', arguments: '{"requete":"pluie"}' } },
        { id: 'web-1-2', type: 'function', function: { name: 'rechercher_web', arguments: '{"requete":"x"}' } },
      ] },
      { role: 'tool', tool_call_id: 'web-1-0', content: 'Résultats pour « météo paris » :\n\n[1] Météo\nhttps://meteo.example/paris\nSoleil' },
      { role: 'tool', tool_call_id: 'web-1-1', content: 'Résultats pour « pluie » :\n\n[2] A\nhttps://a.example\nExtrait de la page : Texte de la page\n\n[3] B\nhttps://b.example\nb' },
      { role: 'tool', tool_call_id: 'web-1-2', content: 'refusé' },
      { role: 'assistant', content: 'Oui.' },
    ])
  })

  it('n’envoie pas de message vide pendant la recherche, et passe en texte sans outils', () => {
    const c = nouvelleConversation('m')
    c.messages = [{ role: 'user', texte: 'q' }, { role: 'assistant', texte: '', recherches: [recherche] }]
    expect(messagesOpenAi(c, { web: true }).at(-1)).toMatchObject({ role: 'tool' })
    expect(messagesOpenAi(c).at(-1)).toEqual({ role: 'assistant', content: texteRecherche(recherche) })
  })

  it('lie les citations aux sources et retire la liste écrite par le modèle', () => {
    const r = citer('Il pleut [2], beau [1](https://x)[9] et [1, 3].\n\n**Sources :**\n[1](https://meteo.example/paris)\n2', [recherche, lue])
    const rendu = document.createElement('div')
    rendu.innerHTML = renderDocument(r.texte)
    expect(rendu.textContent?.trim()).toBe('Il pleut 2, beau 1[9] et 13.')
    expect([...rendu.querySelectorAll('a')].map((a) => [a.className, a.textContent, a.getAttribute('href')])).toEqual([['ia-cite', '2', 'https://a.example'], ['ia-cite', '1', 'https://meteo.example/paris'], ['ia-cite', '1', 'https://meteo.example/paris'], ['ia-cite', '3', 'https://b.example']])
    expect(r.citees.map((x) => [x.numero, x.titre, x.site])).toEqual([[1, 'Météo', 'meteo.example'], [2, 'A', 'a.example'], [3, 'B', 'b.example']])
    expect(citer('Sans recherche [1]', [])).toEqual({ texte: 'Sans recherche [1]', citees: [] })
  })

  it('lit la requête de l’outil', () => {
    expect(lireRequeteWeb('{"requete":"  prix  "}')).toBe('prix')
    expect(lireRequeteWeb('{"requete":""}')).toBeNull()
    expect(lireRequeteWeb('{"req')).toBeNull()
    expect(texteRecherche({ requete: 'z', resultats: [] })).toBe('Aucun résultat pour « z ».')
  })

  it('ne garde que le premier de plusieurs appels d’outil en parallèle', () => {
    const r: { outil?: string; outilNom?: string } = {}
    let n = 0
    for (const [genre, texte] of [['outil_nom', 'rechercher_web'], ['outil', '{"requete":'], ['outil', '"a"}'], ['outil_nom', 'rechercher_web'], ['outil', '{"requete":"b"}']] as const) n = lireOutil(r, { genre, texte }, n)
    expect(r).toEqual({ outilNom: 'rechercher_web', outil: '{"requete":"a"}' })
    expect(lireRequeteWeb(r.outil ?? '')).toBe('a')
  })
})

describe('LoRAs', () => {
  it('reconnaît la base d’un LoRA et sa compatibilité', () => {
    expect(baseImage('o__Z-Image-Turbo-LoRA--detail.safetensors')).toBe('Z-Image')
    expect(baseImage('o__pony-style--x.safetensors')).toBe('SDXL')
    expect(loraCompatible('o__sdxl-lora--a.safetensors', 'import--sd_xl_base_1.0.safetensors')).toBe(true)
    expect(loraCompatible('o__sdxl-lora--a.safetensors', 'unsloth__Z-Image-Turbo-GGUF--z.gguf')).toBe(false)
    expect(loraCompatible('import--mystere.safetensors', 'unsloth__Z-Image-Turbo-GGUF--z.gguf')).toBeNull()
    expect(usageModele('loras', 'import--mystere.safetensors')).toMatch(/non reconnu/)
  })
})

describe('vectorisation SVG', () => {
  it('reconnaît les modèles SVG et ne garde que l’image du dernier message', () => {
    expect(estModeleSvg('markldn__Unlimited-SVG-GGUF--Unlimited-SVG-Q8_0.gguf')).toBe(true)
    expect(usageModele('texte', 'markldn__Unlimited-SVG-GGUF--Unlimited-SVG-Q8_0.gguf')).toMatch(/^Vectorisation/)
    const c = nouvelleConversation('m')
    c.systeme = 'ignoré'
    c.messages = [{ role: 'user', texte: 'a', pieces: [{ nom: 'a', genre: 'image', contenu: 'data:a' }] }, { role: 'assistant', texte: '<svg/>' }, { role: 'user', texte: 'celle-ci', pieces: [{ nom: 'b', genre: 'image', contenu: 'data:b' }] }]
    expect(messagesSvg(c)).toEqual([{ role: 'user', content: [{ type: 'image_url', image_url: { url: 'data:b' } }, { type: 'text', text: 'SVG:' }] }])
  })

  it('extrait un SVG complet d’une réponse', () => {
    expect(extraireSvg('Voici :\n<svg width="1"><path d="M0 0"/></svg>\nfin')).toBe('<svg width="1"><path d="M0 0"/></svg>')
    expect(extraireSvg('<svg width="1"><path')).toBeNull()
    expect(extraireSvg('pas de dessin')).toBeNull()
  })
})

describe('outils choisis un par un', () => {
  const proprietes = (o: Parameters<typeof outilImage>[0]) => Object.keys(outilImage(o).function.parameters.properties)
  it('ne propose le choix création ou retouche que si les deux sont permis', () => {
    expect(proprietes({ creation: true, retouche: true })).toContain('modifier')
    expect(proprietes({ creation: true })).not.toContain('modifier')
    expect(outilImage({ retouche: true }).function.description).toMatch(/^Modifie/)
  })
  it('adapte la consigne et l’outil web à la lecture des pages', () => {
    const c = nouvelleConversation('m')
    c.messages = [{ role: 'user', texte: 'salut' }]
    expect(messagesOpenAi(c, { web: true, pages: false })[0]).toEqual({ role: 'system', content: CONSIGNE_WEB.replace('les pages sont tronquées', 'ne donnent que des extraits') })
    expect(outilWeb({ web: true, pages: false }).function.description).toContain('court extrait')
    expect(messagesOpenAi(c, { retouche: true })[0]).toMatchObject({ role: 'system', content: expect.stringContaining('ne peux pas créer') })
  })

  it('liste toutes les parties d’un modèle découpé', () => {
    expect(cheminsParties('Q4/m-Q4-00001-of-00003.gguf', 3)).toEqual(['Q4/m-Q4-00001-of-00003.gguf', 'Q4/m-Q4-00002-of-00003.gguf', 'Q4/m-Q4-00003-of-00003.gguf'])
    expect(cheminsParties('m-Q4_K_M.gguf')).toEqual(['m-Q4_K_M.gguf'])
    expect(cheminsParties('m-00001-of-00002.gguf', 1)).toEqual(['m-00001-of-00002.gguf'])
  })

  it('n’envoie que l’échantillonnage choisi', () => {
    expect(corpsEchantillonnage(ECHANTILLONNAGE_VIDE)).toEqual({})
    expect(corpsEchantillonnage({ ...ECHANTILLONNAGE_VIDE, top_k: 20, min_p: 0, reflexion: false })).toEqual({ top_k: 20, min_p: 0, chat_template_kwargs: { enable_thinking: false } })
  })

  it('complète les réglages enregistrés d’un modèle', () => {
    const index = { ...INDEX_VIDE, reglagesModeles: { 'm.gguf': { moteur: { tenseurs: ['a=CPU'] }, echantillonnage: {} } as never } }
    const r = reglagesModele(index, 'm.gguf')
    expect(r.moteur.tenseurs).toEqual(['a=CPU'])
    expect(r.moteur.couches_gpu).toBeNull()
    expect(reglagesModele(INDEX_VIDE, 'autre.gguf').echantillonnage).toEqual(ECHANTILLONNAGE_VIDE)
  })

  it('conseille des réglages pour Qwen4 MoE', () => {
    expect(conseilPour('unsloth__Qwen4-35B-A3B-GGUF--Qwen4-35B-A3B-UD-Q4_K_XL-00001-of-00002.gguf')?.reglages.moteur?.tenseurs).toEqual(['per_layer_token_embd=CPU'])
    expect(conseilPour('o__d--gemma-3-4b-it-Q4_K_M.gguf')).toBeNull()
  })
})

describe('vidéos', () => {
  const ti2v = 'QuantStack__Wan2.2-TI2V-5B-GGUF--Wan2.2-TI2V-5B-Q8_0.gguf'
  const bas = 'QuantStack__Wan2.2-T2V-A14B-GGUF--Wan2.2-T2V-A14B-LowNoise-Q4_K_S.gguf'
  const haut = 'QuantStack__Wan2.2-T2V-A14B-GGUF--Wan2.2-T2V-A14B-HighNoise-Q4_K_S.gguf'

  it('reconnaît le rôle et la famille de chaque fichier', () => {
    expect([ti2v, bas, haut, 'city96__umt5-xxl-encoder-gguf--umt5-xxl-encoder-Q5_K_M.gguf', 'Comfy-Org__Wan_2.2_ComfyUI_Repackaged--wan2.2_vae.safetensors'].map(roleVideo)).toEqual(['modele', 'modele', 'bruit', 'encodeur', 'vae'])
    expect(familleVideo(ti2v)?.nom).toBe('Wan 2.2 TI2V 5B')
    expect(familleVideo(bas)?.nom).toBe('Wan 2.2 T2V A14B')
    expect(familleVideo('QuantStack__Wan2.2-I2V-A14B-GGUF--Wan2.2-I2V-A14B-LowNoise-Q4_K_S.gguf')?.depart).toBe('requise')
    expect(familleVideo('o__d--ltx-2.gguf')).toBeNull()
    expect(familleVideo('Green-Sky__FastWan2.2-TI2V-5B-FullAttn-GGUF--FastWan2.2-TI2V-5B-q8_0.gguf')?.rapide?.sigmas).toEqual([1, 0.757, 0.522, 0])
    expect(FAMILLES_VIDEO.every((f) => !f.rapide || f.reglages.etapes === f.rapide.sigmas.length - 1)).toBe(true)
  })

  it('chaque téléchargement conseillé est reconnu dans son rôle', () => {
    for (const f of FAMILLES_VIDEO) {
      const local = (t: { depot: string; fichier: { chemin: string } }) => `${t.depot.replace('/', '__')}--${t.fichier.chemin.split('/').pop()}`
      expect(roleVideo(local(f.modele))).toBe('modele')
      expect(familleVideo(local(f.modele))).toBe(f)
      for (const c of f.composants) {
        expect(roleVideo(local(c.telechargement))).toBe(c.role)
        expect(c.motif.test(local(c.telechargement))).toBe(true)
      }
      expect(tailleFamille(f)).toBeGreaterThan(f.modele.fichier.taille ?? 0)
    }
  })

  it('aligne le nombre d’images sur 4n + 1', () => {
    expect(imagesVideo(5, 24)).toBe(121)
    expect(imagesVideo(5, 16)).toBe(81)
    expect(imagesVideo(10, 24)).toBe(241)
    expect(imagesVideo(30, 24)).toBe(241)
  })

  it('décrit l’usage d’un modèle de vidéos', () => {
    expect(usageModele('videos', ti2v)).toMatch(/^Texte ou image vers vidéo · Wan 2\.2 TI2V 5B/)
    expect(usageModele('videos', haut)).toBe('Composant : modèle « bruit fort » pour Wan 2.2 T2V A14B')
    expect(INDEX_VIDE.videos).toEqual([])
  })
})

describe('outil vidéo', () => {
  it('présente les vidéos créées comme des appels d’outil, avec sa consigne', () => {
    const c = nouvelleConversation('m')
    c.messages = [{ role: 'user', texte: 'un loup' }, { role: 'assistant', texte: '', videos: [{ nom: 'v', invite: 'a wolf running', format: 'video/webm' }] }]
    expect(messagesOpenAi(c, { video: true })).toEqual([
      { role: 'system', content: CONSIGNE_VIDEO },
      { role: 'user', content: 'un loup' },
      { role: 'assistant', content: '', tool_calls: [{ id: 'appel-1-0', type: 'function', function: { name: 'creer_video', arguments: '{"invite":"a wolf running"}' } }] },
      { role: 'tool', tool_call_id: 'appel-1-0', content: 'Vidéo créée et affichée à l’utilisateur.' },
    ])
    expect(messagesOpenAi(c)).toEqual([{ role: 'user', content: 'un loup' }, { role: 'assistant', content: '[Vidéo créée : a wolf running]' }])
  })

  it('propose d’animer une image seulement si le modèle le permet', () => {
    expect(Object.keys(outilVideo('aucune').function.parameters.properties)).toEqual(['invite', 'negatif'])
    expect(Object.keys(outilVideo('option').function.parameters.properties)).toEqual(['invite', 'negatif', 'modifier'])
    expect(outilVideo('requise').function.description).toMatch(/^Anime la dernière image/)
    expect(CHOIX_OUTILS.map((o) => o.cle)).toContain('video')
  })
})

describe('bibliothèque', () => {
  it('mêle discussions, images, vidéos et sessions, de la plus récente à la plus ancienne', () => {
    const index = { ...INDEX_VIDE, conversations: [{ id: 'c1', titre: 'Bail', maj: 30 }], images: [{ nom: 'i.png', invite: 'Affiche', modele: 'f', largeur: 1, hauteur: 1, date: 40 }], videos: [{ nom: 'v.mp4', invite: 'Loup', modele: 'w', largeur: 1, hauteur: 1, images: 1, ips: 1, format: 'mp4', date: 10 }] }
    const r = productions(index, [{ id: 's1', titre: 'Tests', maj: 20 }])
    expect(r.map((p) => [p.genre, p.section])).toEqual([['image', 'i-i.png'], ['discussion', 'c-c1'], ['atelier', 'a-s1'], ['video', 'v-v.mp4']])
  })
})

describe('ressources du moteur', () => {
  it('affiche ce qui est mesuré, avec le total quand il est connu', () => {
    const Go = 1024 ** 3
    expect(lignesRessources({ ram: 9 * Go, ram_totale: 32 * Go, vram: 11 * Go, vram_totale: 16 * Go, lecture: 0, ecriture: 2048 })).toEqual([
      { nom: 'RAM', valeur: '9 Go / 32 Go' }, { nom: 'VRAM', valeur: '11 Go / 16 Go' }, { nom: 'Disque', valeur: 'lecture 0 o/s, écriture 2 Ko/s' },
    ])
    expect(lignesRessources({ ram: 2 * Go, ram_totale: null, vram: null, vram_totale: null, lecture: null, ecriture: null })).toEqual([{ nom: 'RAM', valeur: '2 Go' }])
  })
})

describe('estimation par modèle', () => {
  const Go = 1024 ** 3
  const dense = { architecture: 'llama', contexte_max: null, k_par_jeton: 0, v_par_jeton: 0, fenetre: null, part_lue: 1, part_experts: 0, experts_actifs: 1 }
  const moe = { ...dense, part_lue: 0.19, part_experts: 0.9, experts_actifs: 0.1 }
  it('lit tous les poids par jeton depuis la carte graphique quand tout tient', () => {
    expect(estimerModele(8 * Go, dense, { ram: 32 * Go, vram: 16 * Go }, Go)).toEqual({ total: 9 * Go, place: 'vram', vitesse: DEBITS.vram / (8 * Go) })
  })
  it('lit en mémoire vive la part des experts qui déborde', () => {
    const e = estimerModele(30 * Go, moe, { ram: 32 * Go, vram: 16 * Go }, 2 * Go)
    expect(e.place).toBe('mixte')
    expect(e.vitesse).toBeCloseTo(1 / ((5.7 * Go - 1.6 * Go) / DEBITS.vram + 1.6 * Go / DEBITS.ram))
  })
  it('tout en mémoire vive sans carte graphique, rien si trop grand', () => {
    expect(estimerModele(30 * Go, moe, { ram: 64 * Go, vram: null }, 0).vitesse).toBeCloseTo(DEBITS.ram / (5.7 * Go))
    expect(estimerModele(60 * Go, dense, { ram: 32 * Go, vram: 16 * Go }, 0).vitesse).toBe(null)
  })
  it('recale sur la médiane des vitesses mesurées', () => {
    expect(etalonnage([])).toBe(1)
    expect(etalonnage([{ mesure: 10, estime: 20 }, { mesure: 30, estime: 20 }, { mesure: 20, estime: 20 }])).toBe(1)
    expect(etalonnage([{ mesure: 10, estime: 20 }, { mesure: 0, estime: 20 }])).toBe(0.5)
  })
})

describe('mémoire du contexte', () => {
  const g = { architecture: 'llama', contexte_max: 8192, k_par_jeton: 32768, v_par_jeton: 32768, fenetre: null, part_lue: 1, part_experts: 0, experts_actifs: 1 }
  it('compte le cache K et V selon leur type', () => {
    expect(memoireContexte(g, 8192, null, null)).toBe(1024 ** 3)
    expect(memoireContexte(g, 8192, 'q8_0', 'q8_0')).toBe(Math.round(1024 ** 3 * 17 / 32))
    expect(memoireContexte(g, 8192, 'q8_0', null)).toBe(Math.round(1024 ** 3 * (17 / 64 + 1 / 2)))
  })
  it('dit où tient le total', () => {
    const Go = 1024 ** 3
    expect(placeMemoire(10 * Go, { ram: 32 * Go, vram: 16 * Go })).toBe('vram')
    expect(placeMemoire(20 * Go, { ram: 32 * Go, vram: 16 * Go })).toBe('mixte')
    expect(placeMemoire(50 * Go, { ram: 32 * Go, vram: 16 * Go })).toBe('disque')
    expect(placeMemoire(4 * Go, { ram: 8 * Go, vram: null })).toBe('ram')
    expect(placeMemoire(4 * Go, { ram: null, vram: null })).toBe(null)
  })
})

describe('socle des discussions', () => {
  it('répare un appel d’outil écrit en texte', () => {
    expect(appelEcrit('Je cherche.\n<tool_call>\n{"name": "rechercher_web", "arguments": {"requete": "météo"}}\n</tool_call>', ['rechercher_web'])).toEqual({ nom: 'rechercher_web', arguments: '{"requete":"météo"}', reste: 'Je cherche.' })
    expect(appelEcrit('```json\n{"name":"creer_image","parameters":{"invite":"un chat"}}\n```', ['creer_image'])?.arguments).toBe('{"invite":"un chat"}')
    expect(appelEcrit('{"name":"rechercher_web","arguments":"{\\"requete\\":\\"x\\"}"}', ['rechercher_web'])?.arguments).toBe('{"requete":"x"}')
    expect(appelEcrit('<tool_call>{"name":"rechercher_web","arguments":{}}</tool_call>', ['creer_image'])).toBeNull()
    expect(appelEcrit('Voici du JSON : {"a": 1}', ['rechercher_web'])).toBeNull()
  })

  it('repère une boucle en fin de texte et garde la première occurrence', () => {
    const phrase = 'Je vais vérifier cette information encore une fois. '
    const texte = `Début. ${phrase.repeat(4)}`
    expect(repetition(texte)).toBe(`Début. ${phrase}`.length)
    expect(repetition(`Début. ${phrase.repeat(3)}`)).toBeNull()
    expect(repetition('| --- | --- | --- | --- | --- | --- | --- | --- |\n'.repeat(6))).toBeNull()
  })

  it('ajoute la consigne de base et remplace les anciens messages par leur résumé', () => {
    const c = nouvelleConversation('m.gguf')
    c.messages = [{ role: 'user', texte: 'a' }, { role: 'assistant', texte: 'b' }, { role: 'user', texte: 'c' }]
    c.resume = { texte: 'R', jusque: 2 }
    expect(messagesOpenAi(c, {}, 'Base')).toEqual([{ role: 'system', content: 'Base\n\nRésumé des échanges précédents, qui ne te sont plus montrés :\nR' }, { role: 'user', content: 'c' }])
    c.resume = { texte: 'R', jusque: 9 }
    expect(messagesOpenAi(c)).toHaveLength(3)
    expect(consigneBase(new Date(2026, 11, 19))).toContain('samedi 19 décembre 2026')
  })

  it('résume quand le contexte est presque plein, en gardant les derniers messages', () => {
    const c = nouvelleConversation('m.gguf')
    c.messages = Array.from({ length: 8 }, (_, i) => ({ role: i % 2 ? 'assistant' as const : 'user' as const, texte: 'x'.repeat(300) }))
    expect(aResumer(c, 4096, '')).toBeNull()
    expect(aResumer(c, 900, '')).toEqual({ debut: 0, fin: 8 - MESSAGES_GARDES })
    expect(aResumer(c, null, '')).toBeNull()
    c.resume = { texte: 'R', jusque: 3 }
    expect(aResumer(c, 400, '')).toBeNull()
    const m = messagesResume({ ...c, resume: { texte: 'Ancien', jusque: 1 } }, 1, 3) as { role: string; content: string }[]
    expect(m).toHaveLength(1)
    expect(m[0].content).toContain('Ancien')
    expect(m[0].content).toContain('Assistant : ')
    expect(jetonsEstimes([{ role: 'user', content: [{ type: 'text', text: 'abc' }, { type: 'image_url', image_url: { url: 'data:' } }] }])).toBe(769)
  })
})

describe('premier lancement et mots simples', () => {
  const Go = 1024 ** 3
  const modele = (fichier: string, octets = Go): Modele => ({ genre: 'texte', fichier, taille: octets, projecteur: false }) as Modele

  it('conseille la plus grosse IA qui tient en mémoire, et une légère sinon', () => {
    expect(iaConseillee({ ram_totale: 32 * Go, vram_totale: 12 * Go }).nom).toBe('Gemma 3 12B')
    expect(iaConseillee({ ram_totale: 64 * Go, vram_totale: 24 * Go }).nom).toBe('Gemma 3 27B')
    expect(iaConseillee({ ram_totale: 16 * Go, vram_totale: null }).nom).toBe('Gemma 3 4B')
    expect(iaConseillee({ ram_totale: 6 * Go, vram_totale: null }).nom).toBe('Qwen3 VL 2B')
    expect(iaConseillee({ ram_totale: null, vram_totale: null }).nom).toBe('Qwen3 VL 2B')
    expect(avisMemoire(8 * Go, { ram_totale: 8 * Go, vram_totale: null })).toBe('trop_gros')
  })

  it('distingue deux modèles du même nom par leur taille', () => {
    const liste = [modele('a__x--Qwen3-8B-Q4_K_M.gguf', 5 * Go), modele('a__x--Qwen3-8B-Q8_0.gguf', 9 * Go), modele('a__x--Gemma-3-4b-Q4_K_M.gguf')]
    expect(liste.map((m) => nomParmi(m.fichier, liste))).toEqual(['Qwen3 8B (5 Go)', 'Qwen3 8B (9 Go)', 'Gemma 3 4B'])
    expect(['x-Q2_K.gguf', 'x-Q4_K_M.gguf', 'x-Q8_0.gguf', 'x.gguf'].map(precision)).toEqual(['plus léger, moins précis', 'bon équilibre', 'plus précis, plus lourd', ''])
  })

  it('met de côté les fichiers refusés par un mode et les rend au retour', () => {
    const photo = (nom: string): Piece => ({ nom, genre: 'image', contenu: '' })
    const doc: Piece = { nom: 'a.txt', genre: 'texte', contenu: '' }
    const video = trierPieces('video', [doc, photo('1'), photo('2')])
    expect(video.pieces.map((p) => p.nom)).toEqual(['1'])
    const retour = trierPieces('discuter', video.pieces, video.aCote)
    expect(retour.pieces.map((p) => p.nom).sort()).toEqual(['1', '2', 'a.txt'])
    expect(retour.aCote).toEqual([])
    expect(trierPieces('atelier', [doc]).aCote).toEqual([doc])
  })

  it('cherche dans les titres et dans les messages, sans accents', () => {
    const c = { ...nouvelleConversation('m'), id: 'c', titre: 'Menu', messages: [{ role: 'user' as const, texte: 'Une bûche aux châtaignes' }] }
    const liste = productions(resumer(INDEX_VIDE, c), [])
    expect(motsDiscussion(c)).toBe('une buche aux chataignes')
    expect(chercher(liste, 'menu BUCHE')).toHaveLength(1)
    expect(chercher(liste, 'tarte')).toHaveLength(0)
  })

  it('dit les erreurs en français et garde le détail à part', () => {
    expect(direErreur('annulé')).toBeNull()
    expect(direErreur('error decoding response body')).toMatchObject({ genre: 'reseau', texte: 'Internet s’est coupé.' })
    expect(direErreur('Hugging Face injoignable : error sending request for url (https://x)')).toMatchObject({ genre: 'site' })
    expect(direErreur('téléchargement refusé : HTTP 404')).toMatchObject({ genre: 'site' })
    expect(direErreur('le moteur s’est arrêté (exit code: 0xc0000409)')?.texte).not.toMatch(/exit|0xc/)
    expect(direErreur('Décris l’image à créer.')).toEqual({ genre: 'autre', texte: 'Décris l’image à créer.' })
    expect(etatInterrompu({ recu: 3 * Go, total: 8 * Go, erreur: 'error decoding response body' })).toBe('Internet s’est coupé à 3 Go sur 8 Go.')
    expect(etatInterrompu({ recu: 0, total: null })).toBe('Téléchargement interrompu.')
  })
})
