import { COTE_MAX_IMAGE, TAILLE_MAX_FICHIER, fichierZip, natureFichier, texteDocx, type Piece } from './ia'

async function imageReduite(f: File): Promise<string> {
  const bitmap = await createImageBitmap(f)
  const echelle = Math.min(1, COTE_MAX_IMAGE / Math.max(bitmap.width, bitmap.height))
  const toile = document.createElement('canvas')
  toile.width = Math.round(bitmap.width * echelle)
  toile.height = Math.round(bitmap.height * echelle)
  toile.getContext('2d')?.drawImage(bitmap, 0, 0, toile.width, toile.height)
  bitmap.close()
  return toile.toDataURL('image/jpeg', 0.9)
}

async function textePdf(f: File): Promise<string> {
  const pdfjs = await import('pdfjs-dist')
  pdfjs.GlobalWorkerOptions.workerSrc = new URL('pdfjs-dist/build/pdf.worker.min.mjs', import.meta.url).href
  const chargement = pdfjs.getDocument({ data: new Uint8Array(await f.arrayBuffer()) })
  const doc = await chargement.promise
  const pages: string[] = []
  for (let n = 1; n <= doc.numPages; n++) {
    const contenu = await (await doc.getPage(n)).getTextContent()
    pages.push(contenu.items.map((i) => ('str' in i ? i.str + (i.hasEOL ? '\n' : '') : '')).join(''))
  }
  await chargement.destroy()
  return pages.map((p, i) => `[Page ${i + 1}]\n${p.trim()}`).join('\n\n')
}

export async function lirePiece(f: File): Promise<Piece> {
  const nature = natureFichier(f.name, f.type)
  if (!nature) throw new Error(`« ${f.name} » : type de fichier non pris en charge (images, PDF, docx, texte et code)`)
  if (f.size > TAILLE_MAX_FICHIER) throw new Error(`« ${f.name} » dépasse 20 Mo`)
  if (nature === 'image') return { nom: f.name, genre: 'image', contenu: await imageReduite(f) }
  if (nature === 'pdf') {
    const texte = await textePdf(f)
    if (!texte.replace(/\[Page \d+\]/g, '').trim()) throw new Error(`« ${f.name} » ne contient pas de texte lisible (PDF scanné ?)`)
    return { nom: f.name, genre: 'texte', contenu: texte }
  }
  if (nature === 'docx') {
    const xml = await fichierZip(new Uint8Array(await f.arrayBuffer()), 'word/document.xml')
    if (!xml) throw new Error(`« ${f.name} » n’est pas un document Word lisible`)
    return { nom: f.name, genre: 'texte', contenu: texteDocx(new TextDecoder().decode(xml)) }
  }
  return { nom: f.name, genre: 'texte', contenu: await f.text() }
}
