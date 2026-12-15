export const ESPACE_IA = 'ia'
export const VERROUILLAGE_MS = 10 * 60_000
export const TAILLE_MAX_FICHIER = 20 * 1024 * 1024
export const COTE_MAX_IMAGE = 1536

export type Genre = 'texte' | 'images'

export interface Piece { nom: string; genre: 'image' | 'texte'; contenu: string }
export interface Message { role: 'user' | 'assistant'; texte: string; reflexion?: string; pieces?: Piece[]; erreur?: string }
export interface Conversation {
  id: string
  titre: string
  modele: string
  projecteur: string | null
  systeme: string
  temperature: number
  contexte: number | null
  messages: Message[]
  maj: number
}
export interface ResumeConversation { id: string; titre: string; maj: number }
export interface ImageGeneree { nom: string; invite: string; modele: string; largeur: number; hauteur: number; date: number }
export interface Index { conversations: ResumeConversation[]; images: ImageGeneree[]; modele: string; modeleImages: string }
export interface Modele { genre: Genre; fichier: string; taille: number; projecteur: boolean }
export interface Depot { id: string; telechargements: number; aimes: number }
export interface FichierHf { chemin: string; taille: number | null; projecteur: boolean }
export interface EtatMoteur { disponible: boolean; installe: boolean }
export interface Etat { configure: boolean; deverrouille: boolean; texte: EtatMoteur; images: EtatMoteur }
export interface Morceau { genre: 'texte' | 'reflexion' | 'stats'; texte: string }
export interface Stats { utilise: number; contexte: number | null; vitesse: number }

export const INDEX_VIDE: Index = { conversations: [], images: [], modele: '', modeleImages: '' }
export const CONTEXTES: readonly (number | null)[] = [null, 4096, 8192, 16384, 32768, 65536]
export const FORMATS: readonly { label: string; largeur: number; hauteur: number }[] = [
  { label: 'Carré 512', largeur: 512, hauteur: 512 },
  { label: 'Carré 768', largeur: 768, hauteur: 768 },
  { label: 'Carré 1024', largeur: 1024, hauteur: 1024 },
  { label: 'Portrait 832 × 1216', largeur: 832, hauteur: 1216 },
  { label: 'Paysage 1216 × 832', largeur: 1216, hauteur: 832 },
]

const EXTENSIONS_TEXTE = new Set(['txt', 'md', 'markdown', 'csv', 'tsv', 'json', 'jsonl', 'xml', 'yaml', 'yml', 'toml', 'ini', 'log', 'html', 'htm', 'css', 'scss', 'js', 'mjs', 'cjs', 'ts', 'tsx', 'jsx', 'svelte', 'vue', 'py', 'rs', 'go', 'java', 'kt', 'c', 'h', 'cpp', 'hpp', 'cs', 'php', 'rb', 'swift', 'sh', 'bash', 'ps1', 'bat', 'sql', 'tex', 'srt', 'vtt'])
const EXTENSIONS_IMAGE = new Set(['png', 'jpg', 'jpeg', 'webp', 'gif', 'bmp'])

export type NatureFichier = 'image' | 'texte' | 'pdf' | 'docx' | null

export function natureFichier(nom: string, type: string): NatureFichier {
  const ext = nom.toLowerCase().split('.').pop() ?? ''
  if (type.startsWith('image/') || EXTENSIONS_IMAGE.has(ext)) return 'image'
  if (type === 'application/pdf' || ext === 'pdf') return 'pdf'
  if (ext === 'docx') return 'docx'
  if (type.startsWith('text/') || EXTENSIONS_TEXTE.has(ext)) return 'texte'
  return null
}

export const nouvelId = () => Array.from(crypto.getRandomValues(new Uint8Array(8)), (o) => o.toString(16).padStart(2, '0')).join('')

export function nouvelleConversation(modele: string): Conversation {
  return { id: nouvelId(), titre: 'Nouvelle discussion', modele, projecteur: null, systeme: '', temperature: 0.7, contexte: null, messages: [], maj: Date.now() }
}

export function titreDepuis(texte: string): string {
  const ligne = texte.replace(/\s+/g, ' ').trim()
  if (!ligne) return 'Nouvelle discussion'
  return ligne.length > 60 ? ligne.slice(0, 57).trimEnd() + '…' : ligne
}

function texteAvecFichiers(m: Message): string {
  const fichiers = (m.pieces ?? []).filter((p) => p.genre === 'texte').map((p) => `Fichier « ${p.nom} » :\n\`\`\`\n${p.contenu}\n\`\`\``)
  return [m.texte, ...fichiers].filter(Boolean).join('\n\n')
}

export function messagesOpenAi(c: Conversation): unknown[] {
  const sortie: unknown[] = c.systeme.trim() ? [{ role: 'system', content: c.systeme.trim() }] : []
  for (const m of c.messages) {
    if (m.erreur && !m.texte) continue
    const images = (m.pieces ?? []).filter((p) => p.genre === 'image')
    const texte = texteAvecFichiers(m)
    if (m.role === 'user' && images.length) sortie.push({ role: 'user', content: [{ type: 'text', text: texte }, ...images.map((p) => ({ type: 'image_url', image_url: { url: p.contenu } }))] })
    else sortie.push({ role: m.role, content: texte })
  }
  return sortie
}

export const contientImages = (c: Conversation) => c.messages.some((m) => m.pieces?.some((p) => p.genre === 'image'))

export function projecteurPar(modele: string, modeles: Modele[]): string | null {
  const depot = modele.split('--')[0]
  if (!modele.includes('--') || depot === 'import') return null
  return modeles.find((m) => m.projecteur && m.fichier.startsWith(depot + '--'))?.fichier ?? null
}

export function nomLisible(fichier: string): string {
  const [depot, nom] = fichier.includes('--') ? [fichier.slice(0, fichier.indexOf('--')), fichier.slice(fichier.indexOf('--') + 2)] : ['', fichier]
  const court = nom.replace(/\.(gguf|safetensors|ckpt)$/i, '')
  return depot && depot !== 'import' ? `${court} (${depot.replace('__', '/')})` : court
}

export function quantification(fichier: string): string | null {
  return /(?:^|[-_.])(I?Q\d(?:_[A-Z0-9]+)*|BF16|F16|F32)(?=[-.]|$)/i.exec(fichier.replace(/\.gguf$/i, ''))?.[1].toUpperCase() ?? null
}

export function taille(octets: number | null | undefined): string {
  if (octets == null) return '—'
  const unites = ['o', 'Ko', 'Mo', 'Go', 'To']
  let v = octets
  let i = 0
  while (v >= 1024 && i < unites.length - 1) { v /= 1024; i++ }
  return `${v.toLocaleString('fr-FR', { maximumFractionDigits: i >= 3 ? 1 : 0 })} ${unites[i]}`
}

export function pinValide(pin: string): boolean {
  return /^\d{6,12}$/.test(pin)
}

export function resumer(index: Index, c: Conversation): Index {
  const autres = index.conversations.filter((r) => r.id !== c.id)
  return { ...index, conversations: [{ id: c.id, titre: c.titre, maj: c.maj }, ...autres].sort((a, b) => b.maj - a.maj) }
}

export function texteDocx(xml: string): string {
  const decode: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" }
  return xml
    .replace(/<w:tab\/>/g, '\t')
    .replace(/<w:br\/>|<\/w:p>/g, '\n')
    .replace(/<[^>]+>/g, '')
    .replace(/&(amp|lt|gt|quot|apos);/g, (_, e: string) => decode[e])
    .replace(/&#(\d+);/g, (_, n: string) => String.fromCodePoint(Number(n)))
    .replace(/\n{3,}/g, '\n\n')
    .trim()
}

export async function fichierZip(octets: Uint8Array, chemin: string): Promise<Uint8Array | null> {
  const vue = new DataView(octets.buffer, octets.byteOffset, octets.byteLength)
  let fin = -1
  for (let i = octets.length - 22; i >= Math.max(0, octets.length - 65_557); i--) if (vue.getUint32(i, true) === 0x06054b50) { fin = i; break }
  if (fin < 0) return null
  const nombre = vue.getUint16(fin + 10, true)
  let p = vue.getUint32(fin + 16, true)
  const texte = new TextDecoder()
  for (let n = 0; n < nombre && p + 46 <= octets.length; n++) {
    if (vue.getUint32(p, true) !== 0x02014b50) return null
    const methode = vue.getUint16(p + 10, true)
    const compresse = vue.getUint32(p + 20, true)
    const lgNom = vue.getUint16(p + 28, true)
    const lgExtra = vue.getUint16(p + 30, true)
    const lgComm = vue.getUint16(p + 32, true)
    const local = vue.getUint32(p + 42, true)
    const nom = texte.decode(octets.subarray(p + 46, p + 46 + lgNom))
    p += 46 + lgNom + lgExtra + lgComm
    if (nom !== chemin) continue
    const debut = local + 30 + vue.getUint16(local + 26, true) + vue.getUint16(local + 28, true)
    const donnees = octets.subarray(debut, debut + compresse)
    if (methode === 0) return donnees
    if (methode !== 8) return null
    const flux = new Response(donnees.slice()).body?.pipeThrough(new DecompressionStream('deflate-raw'))
    return flux ? new Uint8Array(await new Response(flux).arrayBuffer()) : null
  }
  return null
}
