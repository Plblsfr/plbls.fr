import { sansAccents } from '@plbls/ui-svelte'

export const ESPACE_IA = 'ia'
export type DelaiVerrou = 'dix' | 'heure' | 'fermeture'
export const DELAIS_VERROU: readonly { valeur: DelaiVerrou; label: string; ms: number | null }[] = [
  { valeur: 'dix', label: 'Dix minutes', ms: 10 * 60_000 },
  { valeur: 'heure', label: 'Une heure', ms: 60 * 60_000 },
  { valeur: 'fermeture', label: 'À la fermeture de Plbls', ms: null },
]
export const PREAVIS_VERROU_MS = 60_000
export const TAILLE_MAX_FICHIER = 20 * 1024 * 1024
export const COTE_MAX_IMAGE = 1536

export type Genre = 'texte' | 'images' | 'loras' | 'videos'

export interface Piece { nom: string; genre: 'image' | 'texte'; contenu: string }
export interface ImageMessage { nom: string; invite: string }
export interface VideoMessage { nom: string; invite: string; format: string }
export interface ResultatWeb { titre: string; url: string; extrait: string; contenu?: string }
export interface RechercheWeb { requete: string; resultats: ResultatWeb[]; echec?: string }
export interface Message { role: 'user' | 'assistant'; texte: string; reflexion?: string; pieces?: Piece[]; erreur?: string; images?: ImageMessage[]; videos?: VideoMessage[]; recherches?: RechercheWeb[]; outil?: string; outilNom?: string; image?: boolean; vitesse?: number; jetons?: number }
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
  outils?: boolean
  retouche?: boolean
  web?: boolean
  pages?: boolean
  video?: boolean
  socle?: boolean
  resume?: Resume
}
export interface Resume { texte: string; jusque: number }
export interface Saisie { texte: string; pieces: Piece[]; aCote?: Piece[]; partir?: boolean }
export const SAISIE_VIDE: Saisie = { texte: '', pieces: [] }
export const saisieVide = (s: Saisie) => !s.texte && !s.pieces.length && !s.aCote?.length
export type Mode = 'discuter' | 'image' | 'video' | 'atelier'

export function trierPieces(mode: Mode, pieces: Piece[], aCote: Piece[] = []): { pieces: Piece[]; aCote: Piece[] } {
  const toutes = [...pieces, ...aCote]
  const place = mode === 'discuter' ? Infinity : mode === 'image' ? 4 : mode === 'video' ? 1 : 0
  const prises = toutes.filter((p) => mode === 'discuter' || p.genre === 'image').slice(0, place)
  return { pieces: prises, aCote: toutes.filter((p) => !prises.includes(p)) }
}
export type GenreProduction = 'discussion' | 'image' | 'video' | 'atelier'
export interface Production { genre: GenreProduction; cle: string; id: string; titre: string; date: number; section: string; format?: string; recherche?: string }

export function productions(index: Index, sessions: { id: string; titre: string; maj: number }[]): Production[] {
  return [
    ...index.conversations.map((c) => ({ genre: 'discussion' as const, cle: `c-${c.id}`, id: c.id, titre: c.titre, date: c.maj, section: `c-${c.id}`, recherche: c.recherche })),
    ...index.images.map((i) => ({ genre: 'image' as const, cle: `i-${i.nom}`, id: i.nom, titre: i.invite, date: i.date, section: `i-${i.nom}` })),
    ...index.videos.map((v) => ({ genre: 'video' as const, cle: `v-${v.nom}`, id: v.nom, titre: v.invite, date: v.date, section: `v-${v.nom}`, format: v.format })),
    ...sessions.map((s) => ({ genre: 'atelier' as const, cle: `a-${s.id}`, id: s.id, titre: s.titre, date: s.maj, section: `a-${s.id}` })),
  ].sort((a, b) => b.date - a.date)
}

export const chercher = (liste: Production[], q: string) => {
  const mots = sansAccents(q).split(/\s+/).filter(Boolean)
  return liste.filter((p) => {
    const texte = `${sansAccents(p.titre)} ${p.recherche ?? ''}`
    return mots.every((m) => texte.includes(m))
  })
}

export const RECHERCHE_MAX = 4000
export const motsDiscussion = (c: Conversation) => [...new Set(sansAccents(c.messages.map((m) => m.texte).join(' ')).match(/[\p{L}\p{N}]{3,}/gu) ?? [])].join(' ').slice(0, RECHERCHE_MAX)

export interface ResumeConversation { id: string; titre: string; maj: number; recherche?: string }
export interface ImageGeneree { nom: string; invite: string; modele: string; largeur: number; hauteur: number; date: number }
export interface VideoGeneree { nom: string; invite: string; modele: string; largeur: number; hauteur: number; images: number; ips: number; format: string; date: number }
export interface Index { conversations: ResumeConversation[]; images: ImageGeneree[]; videos: VideoGeneree[]; modele: string; modeleImages: string; modeleRetouche: string; modeleVideos?: string; reglagesModeles?: Record<string, ReglagesModele>; vitesses?: Record<string, number>; interrompus?: Interrompu[] }
export interface Interrompu { id: string; genre: Genre; depot: string; fichier: FichierHf; libelle: string; recu: number; total: number | null; erreur?: string }
export interface Modele { genre: Genre; fichier: string; taille: number; projecteur: boolean; manquantes?: number }
export interface Depot { id: string; telechargements: number; aimes: number }
export type Avis = 'fluide' | 'lent' | 'trop_gros' | 'moteur_ancien'
export interface FichierHf { chemin: string; taille: number | null; projecteur: boolean; parties?: number; avis?: Avis | null }
export const AVIS: Record<Avis, { ton: 'ok' | 'attention' | 'danger'; texte: string; detail: string }> = {
  fluide: { ton: 'ok', texte: 'Tourne bien', detail: 'Tient dans la mémoire de la carte graphique.' },
  lent: { ton: 'attention', texte: 'Tourne lentement', detail: 'Trop gros pour la carte graphique seule : les réponses seront plus lentes.' },
  trop_gros: { ton: 'danger', texte: 'Trop gros', detail: 'Dépasse la mémoire de cet appareil (carte graphique et mémoire vive) : il ne pourra pas se charger.' },
  moteur_ancien: { ton: 'danger', texte: 'Moteur trop ancien', detail: 'Le moteur installé ne connaît pas encore ce modèle : il lui faut une version plus récente, dans les réglages de l’IA.' },
}
export interface EtatMoteur { disponible: boolean; installe: boolean; version?: string | null; origine?: string | null; maj?: boolean }
export interface Publication { version: string; url: string; sha256: string; taille: number | null }
export interface OptionsMoteur { couches_gpu: number | null; experts_cpu: number | null; tous_experts_cpu: boolean; tenseurs: string[]; fils: number | null; lot: number | null; micro_lot: number | null; flash: string | null; cache_k: string | null; cache_v: string | null; sans_mmap: boolean; mlock: boolean; supplementaires: string }
export interface Echantillonnage { top_p: number | null; top_k: number | null; min_p: number | null; repeat_penalty: number | null; presence_penalty: number | null; max_tokens: number | null; reflexion: boolean | null }
export interface ReglagesModele { moteur: OptionsMoteur; echantillonnage: Echantillonnage; contexte: number | null }
export interface EtatStrata { disponible: boolean; installe: boolean; version: string | null }
export interface Etat { configure: boolean; deverrouille: boolean; texte: EtatMoteur; images: EtatMoteur; strata?: EtatStrata; outils: boolean }
export interface ChoixStrata { id: string; famille: string; modele: string; nom: string; taille: number; memoire: string; prepare: boolean; actif: boolean }
export interface Morceau { genre: 'texte' | 'reflexion' | 'stats' | 'outil' | 'outil_nom'; texte: string }
export interface Stats { utilise: number; contexte: number | null; vitesse: number }

export const OPTIONS_MOTEUR_VIDES: OptionsMoteur = { couches_gpu: null, experts_cpu: null, tous_experts_cpu: false, tenseurs: [], fils: null, lot: null, micro_lot: null, flash: null, cache_k: null, cache_v: null, sans_mmap: false, mlock: false, supplementaires: '' }
export const ECHANTILLONNAGE_VIDE: Echantillonnage = { top_p: null, top_k: null, min_p: null, repeat_penalty: null, presence_penalty: null, max_tokens: null, reflexion: null }
export const TYPES_CACHE = ['f16', 'bf16', 'q8_0', 'q5_1', 'q5_0', 'q4_1', 'q4_0', 'iq4_nl', 'f32'] as const

export function reglagesModele(index: Index, fichier: string): ReglagesModele {
  const r = index.reglagesModeles?.[fichier]
  return { moteur: { ...OPTIONS_MOTEUR_VIDES, ...r?.moteur }, echantillonnage: { ...ECHANTILLONNAGE_VIDE, ...r?.echantillonnage }, contexte: r?.contexte ?? null }
}

export function corpsEchantillonnage(e: Echantillonnage): Record<string, unknown> {
  const { reflexion, ...valeurs } = e
  const corps: Record<string, unknown> = Object.fromEntries(Object.entries(valeurs).filter(([, v]) => v !== null && Number.isFinite(v)))
  if (reflexion !== null) corps.chat_template_kwargs = { enable_thinking: reflexion }
  return corps
}

export interface Conseil { nom: string; motif: RegExp; note: string; reglages: { moteur?: Partial<OptionsMoteur>; echantillonnage?: Partial<Echantillonnage> } }
export const CONSEILS: readonly Conseil[] = [
  { nom: 'Qwen4 MoE', motif: /qwen4.*a\d+b/i, note: 'Table d’embeddings par couche gardée en mémoire vive, échantillonnage conseillé par Qwen (température 1,0 avec réflexion, 0,7 sans).', reglages: { moteur: { tenseurs: ['per_layer_token_embd=CPU'] }, echantillonnage: { top_p: 0.95, top_k: 20, min_p: 0 } } },
]
export const conseilPour = (fichier: string) => CONSEILS.find((c) => c.motif.test(fichier)) ?? null

export function cheminsParties(chemin: string, parties = 1): string[] {
  const m = /^(.*)-00001-of-(\d{5})\.gguf$/i.exec(chemin)
  if (!m || parties < 2) return [chemin]
  return Array.from({ length: parties }, (_, i) => `${m[1]}-${String(i + 1).padStart(5, '0')}-of-${m[2]}.gguf`)
}

export const INDEX_VIDE: Index = { conversations: [], images: [], videos: [], modele: '', modeleImages: '', modeleRetouche: '' }
export const CONTEXTES: readonly (number | null)[] = [null, 4096, 8192, 16384, 32768, 65536, 131072, 262144]
export const FORMATS: readonly { label: string; largeur: number; hauteur: number }[] = [
  { label: 'Carré 512', largeur: 512, hauteur: 512 },
  { label: 'Carré 768', largeur: 768, hauteur: 768 },
  { label: 'Carré 1024', largeur: 1024, hauteur: 1024 },
  { label: 'Portrait 832 × 1216', largeur: 832, hauteur: 1216 },
  { label: 'Paysage 1216 × 832', largeur: 1216, hauteur: 832 },
]
export const ECHANTILLONNEURS: readonly { valeur: string; label: string }[] = [
  { valeur: '', label: 'Automatique' },
  { valeur: 'euler', label: 'Euler' },
  { valeur: 'euler a', label: 'Euler a' },
  { valeur: 'heun', label: 'Heun' },
  { valeur: 'dpm++ 2m', label: 'DPM++ 2M' },
  { valeur: 'dpm++ 2m sde', label: 'DPM++ 2M SDE' },
  { valeur: 'res multistep', label: 'Res multistep' },
]
export const PLANIFICATEURS: readonly { valeur: string; label: string }[] = [
  { valeur: '', label: 'Automatique' },
  { valeur: 'karras', label: 'Karras' },
  { valeur: 'exponential', label: 'Exponentiel' },
  { valeur: 'simple', label: 'Simple' },
  { valeur: 'sgm_uniform', label: 'SGM uniforme' },
  { valeur: 'discrete', label: 'Discret' },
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

export const AIDE_ATELIER = 'Pour écrire ou modifier du code dans un dossier de cet ordinateur.'
export const SANS_IMAGES = 'Créer des images et des vidéos : dans l’app Windows, sur un ordinateur.'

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

export const CONSIGNE_OUTIL = 'Tu peux créer ou modifier des images avec l’outil creer_image. Pour toute demande d’image ou de retouche, appelle cet outil : ne décris jamais l’image en texte à sa place.'
export const CONSIGNE_WEB = 'Tu peux chercher sur internet avec l’outil rechercher_web quand la question porte sur l’actualité, des faits récents ou précis que tu ne connais pas avec certitude. Les résultats sont numérotés et les pages sont tronquées. Quand tu utilises un résultat, cite-le juste après l’information concernée par son numéro entre crochets, par exemple [2] ou [1][3]. N’écris ni adresse ni liste des sources : l’application les affiche sous ta réponse. N’invente jamais de source ; si les résultats ne répondent pas, dis-le.'
export const RECHERCHES_MAX = 3

export interface Outils { creation?: boolean; retouche?: boolean; web?: boolean; pages?: boolean; video?: boolean }

export const avecImages = (o: Outils) => !!(o.creation || o.retouche)

export function consigneImage(o: Outils): string {
  if (o.creation && o.retouche) return CONSIGNE_OUTIL
  if (o.creation) return 'Tu peux créer des images avec l’outil creer_image. Pour toute demande d’image, appelle cet outil : ne décris jamais l’image en texte à sa place. Tu ne peux pas retoucher une image existante : dis-le si on te le demande.'
  if (o.retouche) return 'Tu peux modifier la dernière image de la discussion avec l’outil creer_image. Pour toute demande de retouche, appelle cet outil. Tu ne peux pas créer de nouvelle image : dis-le si on te le demande.'
  return ''
}

export const CONSIGNE_VIDEO = 'Tu peux créer une courte vidéo (quelques secondes) avec l’outil creer_video. Pour toute demande de vidéo ou d’animation, appelle cet outil : ne décris jamais la vidéo en texte à sa place.'

export const consigneWeb = (o: Outils) => !o.web ? '' : o.pages === false ? CONSIGNE_WEB.replace('les pages sont tronquées', 'ne donnent que des extraits') : CONSIGNE_WEB

export interface ChoixOutil { cle: 'outils' | 'retouche' | 'web' | 'pages' | 'video'; label: string; detail: string }
export const CHOIX_OUTILS: readonly ChoixOutil[] = [
  { cle: 'web', label: 'Chercher sur internet', detail: 'L’IA cherche sur DuckDuckGo.' },
  { cle: 'pages', label: 'Lecture des pages trouvées', detail: 'Il lit le début des premières pages, pas seulement les extraits.' },
  { cle: 'outils', label: 'Création d’images', detail: 'Il crée une nouvelle image.' },
  { cle: 'retouche', label: 'Retouche d’images', detail: 'Il modifie la dernière image jointe ou créée.' },
  { cle: 'video', label: 'Création de vidéos', detail: 'Il crée une courte vidéo, ou anime la dernière image.' },
]

export function texteRecherche(r: RechercheWeb, premier = 1): string {
  if (r.echec) return r.echec
  if (!r.resultats.length) return `Aucun résultat pour « ${r.requete} ».`
  return [`Résultats pour « ${r.requete} » :`, ...r.resultats.map((x, i) => [`[${premier + i}] ${x.titre}`, x.url, x.contenu ? `Extrait de la page : ${x.contenu}` : x.extrait].filter(Boolean).join('\n'))].join('\n\n')
}

export interface Source { numero: number; titre: string; url: string; site: string }

export function sourcesRecherches(recherches: RechercheWeb[]): Source[] {
  return recherches.flatMap((r) => r.resultats).map((x, i) => {
    let site = ''
    try {
      site = new URL(x.url).hostname.replace(/^www\./, '')
    } catch {}
    return { numero: i + 1, titre: x.titre, url: x.url, site }
  })
}

export function citer(texte: string, recherches: RechercheWeb[]): { texte: string; citees: Source[] } {
  const sources = sourcesRecherches(recherches)
  if (!sources.length) return { texte, citees: [] }
  const titre = [...texte.matchAll(/^[ \t]*(?:#{1,6}[ \t]*)?[*_]*Sources?[*_]*[ \t]*:?[ \t]*[*_]*[ \t]*$/gim)].at(-1)
  const corps = titre?.index !== undefined ? texte.slice(0, titre.index).trimEnd() : texte
  const citees = new Map<number, Source>()
  const lie = corps.replace(/\[(\d{1,3}(?:\s*,\s*\d{1,3})*)\](?:\(<?[^)\s>]*>?\))?/g, (tout, liste: string) => {
    const trouvees = liste.split(',').map((n) => sources[Number(n.trim()) - 1])
    if (trouvees.some((x) => !x)) return tout
    return trouvees.map((x) => {
      citees.set(x.numero, x)
      return `[${x.numero}](<${x.url.replace(/</g, '%3C').replace(/>/g, '%3E')}>)`
    }).join('')
  })
  return { texte: lie, citees: [...citees.values()].sort((a, b) => a.numero - b.numero) }
}

export const numeros = (recherches: RechercheWeb[]) => recherches.map((_, k) => 1 + recherches.slice(0, k).reduce((n, r) => n + r.resultats.length, 0))

export const consigneBase = (d: Date) => `Nous sommes le ${d.toLocaleDateString('fr-FR', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' })}. Tu fonctionnes en local, sur l’appareil de l’utilisateur. Réponds dans sa langue, directement, sans répéter la question. Utilise le Markdown (listes, tableaux, blocs de code) quand il rend la réponse plus claire. Si tu ne sais pas ou n’es pas sûr, dis-le au lieu d’inventer.`

export const resumeValide = (c: Conversation) => (c.resume && c.resume.jusque <= c.messages.length ? c.resume : null)

export function messagesOpenAi(c: Conversation, outils: Outils = {}, base = ''): unknown[] {
  const resume = resumeValide(c)
  const systeme = [base, c.systeme.trim(), resume ? `Résumé des échanges précédents, qui ne te sont plus montrés :\n${resume.texte}` : '', consigneImage(outils), outils.video ? CONSIGNE_VIDEO : '', consigneWeb(outils)].filter(Boolean).join('\n\n')
  const sortie: unknown[] = systeme ? [{ role: 'system', content: systeme }] : []
  const avecOutils = avecImages(outils) || !!outils.web || !!outils.video
  c.messages.forEach((m, n) => {
    if (n < (resume?.jusque ?? 0)) return
    if (m.erreur && !m.texte && !m.images?.length && !m.recherches?.length) return
    const images = (m.pieces ?? []).filter((p) => p.genre === 'image')
    const creees = m.images ?? []
    const recherches = m.recherches ?? []
    if (avecOutils && recherches.length) {
      const appels = recherches.map((r, k) => ({ id: `web-${n}-${k}`, type: 'function', function: { name: 'rechercher_web', arguments: JSON.stringify({ requete: r.requete }) } }))
      sortie.push({ role: 'assistant', content: '', tool_calls: appels })
      const premiers = numeros(recherches)
      recherches.forEach((r, k) => sortie.push({ role: 'tool', tool_call_id: appels[k].id, content: texteRecherche(r, premiers[k]) }))
      if (!m.texte && !creees.length) return
    }
    const videos = m.videos ?? []
    if (avecOutils && (creees.length || videos.length)) {
      const appels = [...creees.map((img) => ({ nom: 'creer_image', invite: img.invite, resultat: 'Image créée et affichée à l’utilisateur.' })), ...videos.map((v) => ({ nom: 'creer_video', invite: v.invite, resultat: 'Vidéo créée et affichée à l’utilisateur.' }))].map((a, k) => ({ id: `appel-${n}-${k}`, type: 'function', function: { name: a.nom, arguments: JSON.stringify({ invite: a.invite }) }, resultat: a.resultat }))
      sortie.push({ role: 'assistant', content: texteAvecFichiers(m), tool_calls: appels.map(({ resultat: _, ...a }) => a) })
      for (const a of appels) sortie.push({ role: 'tool', tool_call_id: a.id, content: a.resultat })
      return
    }
    const texte = [avecOutils ? '' : recherches.map((r, k) => texteRecherche(r, numeros(recherches)[k])).join('\n\n'), texteAvecFichiers(m), ...creees.map((i) => `[Image créée : ${i.invite}]`), ...videos.map((v) => `[Vidéo créée : ${v.invite}]`)].filter(Boolean).join('\n\n')
    if (m.role === 'user' && images.length) sortie.push({ role: 'user', content: [{ type: 'text', text: texte }, ...images.map((p) => ({ type: 'image_url', image_url: { url: p.contenu } }))] })
    else sortie.push({ role: m.role, content: texte })
  })
  return sortie
}

export const estStrata = (fichier: string) => fichier.startsWith('strata:')
export const ARCHITECTURES_STRATA = ['qwen35moe', 'qwen4exp', 'inkling2', 'inkling2_loop', 'hy_v4_flash', 'nemochonk']
export const estModeleSvg = (fichier: string) => /unlimited[-_ ]?svg/i.test(fichier)

export function extraireSvg(texte: string): string | null {
  const debut = texte.indexOf('<svg')
  const fin = texte.lastIndexOf('</svg>')
  return debut >= 0 && fin > debut ? texte.slice(debut, fin + 6) : null
}

export function messagesSvg(c: Conversation): unknown[] {
  const images = (c.messages.findLast((m) => m.role === 'user')?.pieces ?? []).filter((p) => p.genre === 'image')
  return [{ role: 'user', content: [...images.map((p) => ({ type: 'image_url', image_url: { url: p.contenu } })), { type: 'text', text: 'SVG:' }] }]
}

export const contientImages = (c: Conversation) => c.messages.some((m) => m.pieces?.some((p) => p.genre === 'image'))

export function projecteurPar(modele: string, modeles: Modele[]): string | null {
  const depot = modele.split('--')[0]
  if (!modele.includes('--') || depot === 'import') return null
  return modeles.find((m) => m.projecteur && m.fichier.startsWith(depot + '--'))?.fichier ?? null
}

const SIGLES: Record<string, string> = { vl: 'VL', sd: 'SD', xl: 'XL', sdxl: 'SDXL', gpt: 'GPT', oss: 'OSS', glm: 'GLM', moe: 'MoE', svg: 'SVG', vae: 'VAE' }
const SANS_INTERET = /^(gguf|it|instruct|chat|base|hf|ud|fp\d+|e4m3fn|scaled|pruned|emaonly|imatrix|i1|\d{4})$/i

export function nomLisible(fichier: string): string {
  if (estStrata(fichier)) return `${nomLisible(fichier.startsWith('strata:fichier/') ? fichier.slice(15) : fichier.slice(7).replace('/', '-'))} (Strata)`
  const [depot, nom] = fichier.includes('--') ? [fichier.slice(0, fichier.indexOf('--')), fichier.slice(fichier.indexOf('--') + 2)] : ['', fichier]
  if (/mmproj/i.test(nom)) return depot && depot !== 'import' ? `Lecture des photos pour ${nomLisible(depot.split('__').pop() ?? depot)}` : 'Lecture des photos'
  const court = nom.split('/').pop()!.replace(/\.(gguf|safetensors|ckpt)$/i, '').replace(/-\d{5}-of-\d{5}$/, '')
  const mots = court.replace(QUANTIFICATION, '').split(/[-_\s]+/).filter((m) => m && !SANS_INTERET.test(m))
    .map((m) => SIGLES[m.toLowerCase()] ?? (/^(e|a)?\d+(\.\d+)?[bmk]$/i.test(m) ? m.toUpperCase() : m[0].toUpperCase() + m.slice(1)))
  return mots.join(' ').replace(/^(Z|Qwen) Image\b/, '$1-Image').replace(/^V1 5\b/, 'Stable Diffusion 1.5') || court
}

export function nomParmi(fichier: string, modeles: Modele[]): string {
  const nom = nomLisible(fichier)
  const memes = modeles.filter((m) => nomLisible(m.fichier) === nom)
  const m = memes.find((x) => x.fichier === fichier)
  if (!m || memes.length < 2) return nom
  return memes.some((x) => x !== m && taille(x.taille) === taille(m.taille)) ? `${nom} (${taille(m.taille)}, ${m.fichier.split('__')[0]})` : `${nom} (${taille(m.taille)})`
}

const QUANTIFICATION = /(?:^|[-_.])(I?Q\d(?:_[A-Z0-9]+)*|BF16|F16|F32)(?=[-.]|$)/i

export function quantification(fichier: string): string | null {
  return QUANTIFICATION.exec(fichier.replace(/\.gguf$/i, ''))?.[1].toUpperCase() ?? null
}

export const tempsParJeton = (vitesse: number) => (vitesse > 0 ? 1000 / vitesse : null)

export interface Ressources { ram: number | null; ram_totale: number | null; vram: number | null; vram_totale: number | null; lecture: number | null; ecriture: number | null }
export const LECTURE_DEBORDEMENT = 50 * 1024 * 1024

export function lignesRessources(r: Ressources): { nom: string; valeur: string }[] {
  const sur = (v: number | null, total: number | null) => (total ? `${taille(v)} / ${taille(total)}` : taille(v))
  return [
    ...(r.ram != null ? [{ nom: 'RAM', valeur: sur(r.ram, r.ram_totale) }] : []),
    ...(r.vram != null ? [{ nom: 'VRAM', valeur: sur(r.vram, r.vram_totale) }] : []),
    ...(r.lecture != null && r.ecriture != null ? [{ nom: 'Disque', valeur: `lecture ${taille(r.lecture)}/s, écriture ${taille(r.ecriture)}/s` }] : []),
  ]
}

export interface Gabarit { architecture: string; contexte_max: number | null; k_par_jeton: number; v_par_jeton: number; fenetre: number | null; part_lue: number; part_experts: number; experts_actifs: number }
export interface Memoire { gabarit: Gabarit; ram: number | null; vram: number | null }
const OCTETS_CACHE: Record<string, number> = { f32: 4, f16: 2, bf16: 2, q8_0: 34 / 32, q4_0: 18 / 32, q4_1: 20 / 32, iq4_nl: 18 / 32, q5_0: 22 / 32, q5_1: 24 / 32 }

export function memoireContexte(g: Gabarit, jetons: number, cacheK: string | null, cacheV: string | null): number {
  const octets = (t: string | null) => OCTETS_CACHE[t ?? 'f16'] ?? 2
  return Math.round(jetons * (g.k_par_jeton * octets(cacheK) + g.v_par_jeton * octets(cacheV)))
}

export function placeMemoire(total: number, m: Pick<Memoire, 'ram' | 'vram'>): 'vram' | 'ram' | 'mixte' | 'disque' | null {
  if (m.vram && total <= m.vram) return 'vram'
  if (!m.ram) return null
  if (!m.vram) return total <= m.ram ? 'ram' : 'disque'
  return total <= m.vram + m.ram ? 'mixte' : 'disque'
}

export const DEBITS = { vram: 400e9, ram: 50e9 }
export interface Estimation { total: number; place: ReturnType<typeof placeMemoire>; vitesse: number | null }

export function estimerModele(poids: number, g: Gabarit, m: Pick<Memoire, 'ram' | 'vram'>, kv: number): Estimation {
  const total = poids + kv
  const place = placeMemoire(total, m)
  if (!place || place === 'disque') return { total, place, vitesse: null }
  const lus = poids * g.part_lue
  const experts = poids * g.part_experts
  const autres = (lus - experts * g.experts_actifs) / Math.max(1, poids - experts)
  const deborde = m.vram ? Math.max(0, total - m.vram) : poids
  const lusRam = Math.min(deborde, experts) * g.experts_actifs + Math.max(0, deborde - experts) * autres
  return { total, place, vitesse: 1 / ((lus - lusRam) / DEBITS.vram + lusRam / DEBITS.ram) }
}

export function etalonnage(paires: { mesure: number; estime: number }[]): number {
  const r = paires.filter((p) => p.mesure > 0 && p.estime > 0).map((p) => p.mesure / p.estime).sort((a, b) => a - b)
  return r.length ? r[Math.floor(r.length / 2)] : 1
}

export const kilo = (n: number) => (n < 1000 ? String(n) : `${(n / 1024).toLocaleString('fr-FR', { maximumFractionDigits: 1 })} k`)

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
  return { ...index, conversations: [{ id: c.id, titre: c.titre, maj: c.maj, recherche: motsDiscussion(c) }, ...autres].sort((a, b) => b.maj - a.maj) }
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

export type Composant = 'vae' | 'encodeur' | 'vision'
export type RoleImage = 'modele' | Composant
export type Action = 'creation' | 'retouche'

export const LIBELLES_ACTION: Record<Action, string> = { creation: 'Création de l’image', retouche: 'Retouche de l’image' }

export function roleImage(fichier: string): RoleImage {
  const nom = (fichier.includes('--') ? fichier.slice(fichier.indexOf('--') + 2) : fichier).toLowerCase().replace(/\.(gguf|safetensors|ckpt)$/, '')
  if (nom.includes('mmproj')) return 'vision'
  if (/(^|[-_.])v?ae([-_.]|$)/.test(nom)) return 'vae'
  if (/qwen[-_]?\d|t5xxl|clip_[lg]|text[-_]?encoder/.test(nom)) return 'encodeur'
  return 'modele'
}

export interface Telechargement { libelle: string; depot: string; fichier: FichierHf }
export interface Famille { nom: string; motif: RegExp; retouche: boolean; reglages: { etapes: number; guidage: number }; composants: { role: Composant; motif: RegExp; telechargement: Telechargement }[] }

const fichierHf = (chemin: string, taille: number): FichierHf => ({ chemin, taille, projecteur: false })

export const FAMILLES: readonly Famille[] = [
  {
    nom: 'Qwen-Image-Edit',
    motif: /qwen[-_ ]?image[-_ ]?edit/i,
    retouche: true,
    reglages: { etapes: 20, guidage: 2.5 },
    composants: [
      { role: 'vae', motif: /qwen[-_]?image[-_]?vae/i, telechargement: { libelle: 'VAE de Qwen-Image', depot: 'Comfy-Org/Qwen-Image_ComfyUI', fichier: fichierHf('split_files/vae/qwen_image_vae.safetensors', 253_806_246) } },
      { role: 'encodeur', motif: /qwen2\.?5[-_ ]?vl/i, telechargement: { libelle: 'Encodeur Qwen2.5-VL-7B', depot: 'unsloth/Qwen2.5-VL-7B-Instruct-GGUF', fichier: fichierHf('Qwen2.5-VL-7B-Instruct-Q4_K_M.gguf', 4_683_072_384) } },
      { role: 'vision', motif: /qwen2\.?5[-_ ]?vl/i, telechargement: { libelle: 'Vision de Qwen2.5-VL (mmproj)', depot: 'unsloth/Qwen2.5-VL-7B-Instruct-GGUF', fichier: fichierHf('mmproj-F16.gguf', 1_354_163_040) } },
    ],
  },
  {
    nom: 'Z-Image',
    motif: /z[-_ ]?image/i,
    retouche: false,
    reglages: { etapes: 8, guidage: 1 },
    composants: [
      { role: 'vae', motif: /z[-_ ]?image|--ae\.|flux/i, telechargement: { libelle: 'VAE (ae)', depot: 'Comfy-Org/Z-Image-Turbo', fichier: fichierHf('split_files/vae/ae.safetensors', 335_304_388) } },
      { role: 'encodeur', motif: /qwen3/i, telechargement: { libelle: 'Encodeur Qwen3-4B', depot: 'unsloth/Qwen3-4B-Instruct-2507-GGUF', fichier: fichierHf('Qwen3-4B-Instruct-2507-Q4_K_M.gguf', 2_497_281_120) } },
    ],
  },
]

export const FAMILLE_SIMPLE: Famille = { nom: 'Stable Diffusion (SD 1.5, SDXL)', motif: /$^/, retouche: false, reglages: { etapes: 20, guidage: 7 }, composants: [] }

export const familleImage = (fichier: string) => FAMILLES.find((f) => f.motif.test(fichier)) ?? FAMILLE_SIMPLE

export const reglagesImage = (fichier: string) => familleImage(fichier).reglages

export const ROLES: Record<Composant, string> = { vae: 'VAE', encodeur: 'encodeur de texte', vision: 'vision (mmproj)' }

const BASES: readonly [RegExp, string][] = [
  [/z[-_ ]?image/i, 'Z-Image'],
  [/qwen[-_ ]?image/i, 'Qwen-Image'],
  [/flux/i, 'Flux'],
  [/sdxl|sd[-_ ]?xl|[-_ ]xl[-_ .]|pony|illustrious|noob/i, 'SDXL'],
  [/sd[-_ ]?1\.?5|sd15|v1[-_]5/i, 'SD 1.5'],
]

export const baseImage = (fichier: string) => BASES.find(([motif]) => motif.test(fichier))?.[1] ?? null

export function loraCompatible(lora: string, modele: string): boolean | null {
  const a = baseImage(lora)
  const b = baseImage(modele)
  return a && b ? a === b : null
}

export function usageModele(genre: Genre, fichier: string): string {
  if (genre === 'videos') return usageVideo(fichier)
  if (genre === 'loras') {
    const base = baseImage(fichier)
    if (base === 'Flux') return 'LoRA pour Flux : aucun modèle Flux n’est pris en charge ici'
    return base ? `LoRA pour ${base} : ne marche qu’avec un modèle ${base}` : 'LoRA : modèle de base non reconnu, vérifie-le sur la page du dépôt'
  }
  if (genre === 'texte') {
    if (estStrata(fichier)) return 'Moteur Strata : préparé depuis la page Modèles, supprimer efface ses fichiers'
    if (estModeleSvg(fichier) && !fichier.toLowerCase().includes('mmproj')) return 'Vectorisation : redessine une image jointe en SVG (pas une discussion) · demande son fichier mmproj'
    if (fichier.toLowerCase().includes('mmproj')) return 'Projecteur : permet au modèle de texte du même dépôt de lire les images'
    return /[-_.]vl[-_.]|vision|gemma[-_ ]?[34]|llava|pixtral|mistral[-_ ]?small[-_ ]?3/i.test(fichier) ? 'Discussion · lit les images avec son fichier mmproj' : 'Discussion'
  }
  const role = roleImage(fichier)
  if (role !== 'modele') {
    const pour = FAMILLES.filter((f) => f.composants.some((c) => c.role === role && c.motif.test(fichier))).map((f) => f.nom)
    return `Composant : ${ROLES[role]}${pour.length ? ` pour ${pour.join(', ')}` : ', ne sert pas seul'}`
  }
  const f = familleImage(fichier)
  const usage = f.retouche ? 'Retouche d’images (édition par consigne)' : 'Création d’images · retouche approximative'
  return `${usage} · ${f.nom}${f.composants.length ? ` · demande aussi : ${f.composants.map((c) => c.telechargement.libelle).join(', ')}` : ''}`
}

export function precision(fichier: string): string {
  const n = Number(/^I?Q(\d)/.exec(quantification(fichier) ?? '')?.[1] ?? (quantification(fichier) ? 16 : 0))
  return !n ? '' : n < 4 ? 'plus léger, moins précis' : n < 6 ? 'bon équilibre' : 'plus précis, plus lourd'
}

export const accompagne = (m: Pick<Modele, 'genre' | 'fichier' | 'projecteur'>) => m.projecteur || (m.genre === 'images' && roleImage(m.fichier) !== 'modele') || (m.genre === 'videos' && roleVideo(m.fichier) !== 'modele')

export function usageSimple(genre: Genre, fichier: string, photos = false): string {
  if (genre === 'loras') return baseImage(fichier) ? `Style pour ${baseImage(fichier)}` : 'Style pour les images'
  if (genre === 'videos') {
    const depart = roleVideo(fichier) === 'modele' ? familleVideo(fichier)?.depart : undefined
    return depart === 'requise' ? 'Animer une photo' : depart === 'option' ? 'Créer une vidéo ou animer une photo' : depart ? 'Créer une vidéo' : 'Fichier d’accompagnement'
  }
  if (genre === 'images') return roleImage(fichier) !== 'modele' ? 'Fichier d’accompagnement' : familleImage(fichier).retouche ? 'Modifier une image' : 'Créer une image'
  if (/mmproj/i.test(fichier)) return 'Permet à l’IA du même nom de lire les photos'
  if (estModeleSvg(fichier)) return 'Redessiner une image en dessin vectoriel'
  return photos ? 'Discuter, lit aussi les photos' : 'Discuter'
}

const GIO = 1024 ** 3
export type Materiel = Pick<Ressources, 'ram_totale' | 'vram_totale'>

export function avisMemoire(octets: number, m: Materiel): Avis | null {
  if (!m.ram_totale) return null
  const besoin = octets * 1.1 + GIO
  const vram = m.vram_totale ?? 0
  return besoin <= vram ? 'fluide' : besoin <= vram + Math.max(0, m.ram_totale - 4 * GIO) ? 'lent' : 'trop_gros'
}

export interface Conseillee { nom: string; fichiers: { genre: Genre; telechargement: Telechargement }[] }
const gemma = (nom: string, depot: string, octets: number, vision: number): Conseillee => ({ nom, fichiers: [
  { genre: 'texte', telechargement: { libelle: nom, depot, fichier: { chemin: `${depot.split('/')[1].replace(/-GGUF$/, '')}-Q4_K_M.gguf`, taille: octets, projecteur: false } } },
  { genre: 'texte', telechargement: { libelle: 'Lecture des photos', depot, fichier: { chemin: 'mmproj-F16.gguf', taille: vision, projecteur: true } } },
] })
export const IA_CONSEILLEES: readonly Conseillee[] = [
  gemma('Gemma 3 27B', 'unsloth/gemma-3-27b-it-GGUF', 16_546_688_736, 857_739_392),
  gemma('Gemma 3 12B', 'unsloth/gemma-3-12b-it-GGUF', 7_300_778_336, 854_200_448),
  gemma('Gemma 3 4B', 'unsloth/gemma-3-4b-it-GGUF', 2_489_894_016, 851_251_328),
  gemma('Qwen3 VL 2B', 'unsloth/Qwen3-VL-2B-Instruct-GGUF', 1_107_410_624, 819_395_232),
]
export const tailleConseillee = (c: Conseillee) => c.fichiers.reduce((n, f) => n + (f.telechargement.fichier.taille ?? 0), 0)

export function iaConseillee(m: Materiel): Conseillee {
  const legeres = IA_CONSEILLEES.slice(-2)
  return IA_CONSEILLEES.find((c) => avisMemoire(tailleConseillee(c), m) === 'fluide')
    ?? legeres.find((c) => tailleConseillee(c) * 1.1 + GIO <= (m.ram_totale ?? 0) / 2)
    ?? legeres[1]
}

export const imageConseillee = (): Conseillee => ({ nom: 'Z-Image Turbo', fichiers: [
  { libelle: 'Z-Image Turbo', depot: 'unsloth/Z-Image-Turbo-GGUF', fichier: fichierHf('z-image-turbo-Q4_K_M.gguf', 3_850_130_496) },
  ...familleImage('z-image').composants.map((c) => c.telechargement),
].map((telechargement) => ({ genre: 'images' as const, telechargement })) })

export const videoConseillee = (f: FamilleVideo = FAMILLES_VIDEO[0]): Conseillee => ({ nom: f.nom, fichiers: [f.modele, ...f.composants.map((c) => c.telechargement)].map((telechargement) => ({ genre: 'videos' as const, telechargement })) })

export const fichierLocal = (t: Telechargement) => `${t.depot.replace('/', '__')}--${t.fichier.chemin.split('/').pop()}`

export type Panne = 'reseau' | 'site' | 'moteur' | 'verrou' | 'autre'
export function direErreur(brut: string): { genre: Panne; texte: string; detail?: string } | null {
  if (!brut || /^annulé$/i.test(brut)) return null
  if (/^(Hugging Face|GitHub) (injoignable|répond)|téléchargement refusé/.test(brut)) return { genre: 'site', texte: 'Le site des modèles ne répond pas.', detail: brut }
  if (/moteur (s’est arrêté|ne répond pas)|exit code|0xc0|ggml|llama_|out of memory/i.test(brut)) return { genre: 'moteur', texte: 'L’IA s’est arrêtée, sans doute par manque de mémoire. Réessaie, ou choisis une IA plus légère.', detail: brut }
  if (/espace IA verrouillé/i.test(brut)) return { genre: 'verrou', texte: 'L’IA est verrouillée. Tape ton code pour continuer.' }
  if (/code PIN incorrect/i.test(brut)) return { genre: 'autre', texte: 'Code incorrect. Réessaie.' }
  if (/no space left|not enough space|os error (28|112)\b/i.test(brut)) return { genre: 'autre', texte: 'Il n’y a plus assez de place sur cet appareil.', detail: brut }
  if (/error (decoding|sending|reading)|connection|dns|timed out|network/i.test(brut)) return { genre: 'reseau', texte: 'Internet s’est coupé.', detail: brut }
  if (/\berror\b|os error|HTTP \d|failed|panic/i.test(brut)) return { genre: 'autre', texte: 'Ça n’a pas marché. Réessaie.', detail: brut }
  return { genre: 'autre', texte: brut }
}

export const etatInterrompu = (t: Pick<Interrompu, 'recu' | 'total' | 'erreur'>) => {
  const ou = t.recu && t.total ? ` à ${taille(t.recu)} sur ${taille(t.total)}` : ''
  const panne = direErreur(t.erreur ?? '')
  return !panne ? `Téléchargement interrompu${ou}.` : panne.genre === 'reseau' ? `Internet s’est coupé${ou}.` : panne.texte
}

const RETOUCHE_EXEMPLE = 'consigne courte qui dit seulement ce qui change et ce qu’il faut garder, par exemple « Replace their jackets with French army jackets. Keep their faces, pose and background unchanged. »'

export function outilImage(o: Outils) {
  const description = o.creation && o.retouche
    ? 'Crée une image avec le modèle d’images de cet appareil, ou modifie la dernière image de la discussion. À utiliser quand on demande une image, un dessin, une photo ou une retouche.'
    : o.creation ? 'Crée une nouvelle image avec le modèle d’images de cet appareil. À utiliser quand on demande une image, un dessin ou une photo.'
    : 'Modifie la dernière image de la discussion (jointe ou créée) avec le modèle d’images de cet appareil. À utiliser quand on demande une retouche.'
  const invite = o.creation && o.retouche
    ? `En anglais. Nouvelle image : description détaillée, comme un prompt Stable Diffusion. Retouche : ${RETOUCHE_EXEMPLE}`
    : o.creation ? 'En anglais. Description détaillée, comme un prompt Stable Diffusion.' : `En anglais. ${RETOUCHE_EXEMPLE}`
  return {
    type: 'function',
    function: {
      name: 'creer_image',
      description,
      parameters: {
        type: 'object',
        properties: {
          invite: { type: 'string', description: invite },
          negatif: { type: 'string', description: 'Ce qu’il faut éviter dans l’image (facultatif)' },
          ...(o.creation && o.retouche ? { modifier: { type: 'boolean', description: 'true pour retoucher la dernière image de la discussion (jointe ou créée) au lieu d’en créer une nouvelle ; une image jointe au dernier message est toujours retouchée' } } : {}),
        },
        required: ['invite'],
      },
    },
  }
}

export const outilVideo = (depart: ImageDepart) => ({
  type: 'function',
  function: {
    name: 'creer_video',
    description: depart === 'requise'
      ? 'Anime la dernière image de la discussion (jointe ou créée) en une courte vidéo de quelques secondes, avec le modèle de vidéos de cet appareil.'
      : 'Crée une courte vidéo de quelques secondes avec le modèle de vidéos de cet appareil. À utiliser quand on demande une vidéo, une animation ou un clip.',
    parameters: {
      type: 'object',
      properties: {
        invite: { type: 'string', description: 'En anglais. Ce qu’on voit et ce qui bouge : sujet, action, mouvement de caméra, ambiance, comme un prompt de génération vidéo.' },
        negatif: { type: 'string', description: 'Ce qu’il faut éviter dans la vidéo (facultatif)' },
        ...(depart === 'option' ? { modifier: { type: 'boolean', description: 'true pour animer la dernière image de la discussion (jointe ou créée) au lieu de partir de rien ; une image jointe au dernier message est toujours animée' } } : {}),
      },
      required: ['invite'],
    },
  },
})

export const outilWeb = (o: Outils) => ({
  type: 'function',
  function: {
    name: 'rechercher_web',
    description: `Cherche sur internet (DuckDuckGo) et renvoie les premiers résultats numérotés : titre, adresse, ${o.pages === false ? 'et un court extrait' : 'et le début du texte des premières pages (tronqué)'}. L’utilisateur doit l’autoriser : il peut refuser.`,
    parameters: {
      type: 'object',
      properties: { requete: { type: 'string', description: 'Mots-clés de la recherche, courts et précis, dans la langue la plus utile pour trouver la réponse' } },
      required: ['requete'],
    },
  },
})

export function lireRequeteWeb(texte: string): string | null {
  try {
    const v = JSON.parse(texte) as Record<string, unknown>
    return typeof v.requete === 'string' && v.requete.trim() ? v.requete.trim().slice(0, 400) : null
  } catch {
    return null
  }
}

export interface AppelImage { invite: string; negatif: string; modifier: boolean }

export function lireAppel(texte: string): AppelImage | null {
  try {
    const v = JSON.parse(texte) as Record<string, unknown>
    const invite = typeof v.invite === 'string' ? v.invite.trim() : ''
    return invite ? { invite, negatif: typeof v.negatif === 'string' ? v.negatif.trim() : '', modifier: v.modifier === true } : null
  } catch {
    return null
  }
}

export function dimensionsSource(largeur: number, hauteur: number, cote = 1024): { largeur: number; hauteur: number } {
  const echelle = cote / Math.max(largeur, hauteur, 1)
  const arrondi = (n: number) => Math.max(64, Math.round((n * echelle) / 64) * 64)
  return { largeur: arrondi(largeur), hauteur: arrondi(hauteur) }
}

const imagesJointes = (m: Message | undefined) => (m?.pieces ?? []).filter((p) => p.genre === 'image').map((p) => p.contenu)

export function sourcesConversation(c: Conversation, modifier: boolean): { pieces: string[]; noms: string[] } {
  const pieces = imagesJointes(c.messages.findLast((m) => m.role === 'user'))
  if (pieces.length || !modifier) return { pieces, noms: [] }
  for (const m of [...c.messages].reverse()) {
    const creee = m.images?.at(-1)
    if (creee) return { pieces: [], noms: [creee.nom] }
    if (imagesJointes(m).length) return { pieces: imagesJointes(m), noms: [] }
  }
  return { pieces: [], noms: [] }
}

function chercherCles(v: unknown, sortie: Record<string, unknown>) {
  if (typeof v === 'string' && v.trim().startsWith('{')) {
    try {
      chercherCles(JSON.parse(v), sortie)
    } catch {}
  } else if (v && typeof v === 'object') {
    for (const [cle, valeur] of Object.entries(v)) {
      if (['invite', 'negatif', 'modifier'].includes(cle) && !(cle in sortie) && typeof valeur !== 'object') sortie[cle] = valeur
      else chercherCles(valeur, sortie)
    }
  }
}

export function appelDansTexte(texte: string): { appel: string; reste: string } | null {
  const debut = texte.indexOf('{')
  const fin = texte.lastIndexOf('}')
  if (!texte.includes('creer_image') || debut < 0 || fin < debut) return null
  const bloc = texte.slice(debut, fin + 1)
  const cles: Record<string, unknown> = {}
  try {
    chercherCles(JSON.parse(bloc), cles)
  } catch {
    const invite = /invite\\?"\s*:\s*\\?"(.+?)\\?"\s*[,}]/s.exec(bloc)?.[1]
    if (invite) cles.invite = invite.replace(/\\"/g, '"')
  }
  if (typeof cles.invite !== 'string' || !cles.invite.trim()) return null
  const reste = (texte.slice(0, debut) + texte.slice(fin + 1)).replace(/```(?:json)?\s*```/g, '').trim()
  return { appel: JSON.stringify(cles), reste }
}

export type RoleVideo = 'modele' | 'bruit' | 'vae' | 'encodeur'
export type ImageDepart = 'aucune' | 'option' | 'requise'
export interface ReglagesVideo { format: number; ips: number; etapes: number; guidage: number; decalage: number }
export interface FamilleVideo { nom: string; motif: RegExp; depart: ImageDepart; note: string; reglages: ReglagesVideo; rapide?: { methode: 'lcm'; sigmas: number[] }; modele: Telechargement; composants: { role: Exclude<RoleVideo, 'modele'>; motif: RegExp; telechargement: Telechargement }[] }

export const FORMATS_VIDEO: readonly { label: string; largeur: number; hauteur: number }[] = [
  { label: 'Paysage 832 × 480', largeur: 832, hauteur: 480 },
  { label: 'Portrait 480 × 832', largeur: 480, hauteur: 832 },
  { label: 'Paysage 1280 × 704 (720p)', largeur: 1280, hauteur: 704 },
  { label: 'Portrait 704 × 1280 (720p)', largeur: 704, hauteur: 1280 },
]

export function roleVideo(fichier: string): RoleVideo {
  const nom = (fichier.includes('--') ? fichier.slice(fichier.indexOf('--') + 2) : fichier).toLowerCase()
  if (/umt5|t5xxl/.test(nom)) return 'encodeur'
  if (/(^|[-_.])vae([-_.]|$)/.test(nom)) return 'vae'
  if (/high[-_ ]?noise/.test(nom)) return 'bruit'
  return 'modele'
}

const UMT5: Telechargement = { libelle: 'Encodeur de texte UMT5-XXL (Q5_K_M)', depot: 'city96/umt5-xxl-encoder-gguf', fichier: fichierHf('umt5-xxl-encoder-Q5_K_M.gguf', 4_145_878_880) }
const VAE_WAN21: Telechargement = { libelle: 'VAE de Wan 2.1', depot: 'Comfy-Org/Wan_2.1_ComfyUI_repackaged', fichier: fichierHf('split_files/vae/wan_2.1_vae.safetensors', 253_815_318) }
const encodeurWan = { role: 'encodeur' as const, motif: /umt5/i, telechargement: UMT5 }
const VAE_WAN22 = { role: 'vae' as const, motif: /wan2\.2_vae/i, telechargement: { libelle: 'VAE de Wan 2.2', depot: 'Comfy-Org/Wan_2.2_ComfyUI_Repackaged', fichier: fichierHf('split_files/vae/wan2.2_vae.safetensors', 1_409_400_960) } }
const vaeWan21 = { role: 'vae' as const, motif: /wan_2\.1_vae/i, telechargement: VAE_WAN21 }
const REGLAGES_A14B: ReglagesVideo = { format: 0, ips: 16, etapes: 20, guidage: 3.5, decalage: 3 }

export const FAMILLES_VIDEO: readonly FamilleVideo[] = [
  {
    nom: 'FastWan 2.2 TI2V 5B (rapide)',
    motif: /fastwan/i,
    depart: 'option',
    note: 'Version distillée du TI2V 5B : 3 étapes sans guidage au lieu de 20 avec, donc une dizaine de fois plus rapide, pour un rendu un peu moins fin. Mêmes composants que le TI2V 5B.',
    reglages: { format: 0, ips: 16, etapes: 3, guidage: 1, decalage: 5 },
    rapide: { methode: 'lcm', sigmas: [1, 0.757, 0.522, 0] },
    modele: { libelle: 'FastWan 2.2 TI2V 5B (Q8_0)', depot: 'Green-Sky/FastWan2.2-TI2V-5B-FullAttn-GGUF', fichier: fichierHf('FastWan2.2-TI2V-5B-q8_0.gguf', 5_412_844_128) },
    composants: [VAE_WAN22, encodeurWan],
  },
  {
    nom: 'Wan 2.2 TI2V 5B',
    motif: /ti2v[-_ ]?5b/i,
    depart: 'option',
    note: 'Le plus léger (environ 8 Go de mémoire graphique) : texte vers vidéo, ou image de départ vers vidéo. Conçu pour le 720p à 24 images/s.',
    reglages: { format: 2, ips: 24, etapes: 20, guidage: 5, decalage: 5 },
    modele: { libelle: 'Wan 2.2 TI2V 5B (Q8_0)', depot: 'QuantStack/Wan2.2-TI2V-5B-GGUF', fichier: fichierHf('Wan2.2-TI2V-5B-Q8_0.gguf', 5_400_179_040) },
    composants: [VAE_WAN22, encodeurWan],
  },
  {
    nom: 'Wan 2.2 T2V A14B',
    motif: /t2v[-_ ]?a14b/i,
    depart: 'aucune',
    note: 'Rendu plus propre, beaucoup plus lent : deux modèles de 14 milliards de paramètres (bruit fort puis bruit faible), gardés en mémoire vive et chargés à tour de rôle sur la carte graphique.',
    reglages: REGLAGES_A14B,
    modele: { libelle: 'Wan 2.2 T2V A14B, bruit faible (Q4_K_S)', depot: 'QuantStack/Wan2.2-T2V-A14B-GGUF', fichier: fichierHf('LowNoise/Wan2.2-T2V-A14B-LowNoise-Q4_K_S.gguf', 8_746_512_896) },
    composants: [{ role: 'bruit', motif: /t2v[-_ ]?a14b[-_ ]?high[-_ ]?noise/i, telechargement: { libelle: 'Wan 2.2 T2V A14B, bruit fort (Q4_K_S)', depot: 'QuantStack/Wan2.2-T2V-A14B-GGUF', fichier: fichierHf('HighNoise/Wan2.2-T2V-A14B-HighNoise-Q4_K_S.gguf', 8_746_512_896) } }, vaeWan21, encodeurWan],
  },
  {
    nom: 'Wan 2.2 I2V A14B',
    motif: /i2v[-_ ]?a14b/i,
    depart: 'requise',
    note: 'Anime une image de départ, avec la qualité du 14B. Mêmes besoins que le T2V A14B.',
    reglages: REGLAGES_A14B,
    modele: { libelle: 'Wan 2.2 I2V A14B, bruit faible (Q4_K_S)', depot: 'QuantStack/Wan2.2-I2V-A14B-GGUF', fichier: fichierHf('LowNoise/Wan2.2-I2V-A14B-LowNoise-Q4_K_S.gguf', 8_748_151_296) },
    composants: [{ role: 'bruit', motif: /i2v[-_ ]?a14b[-_ ]?high[-_ ]?noise/i, telechargement: { libelle: 'Wan 2.2 I2V A14B, bruit fort (Q4_K_S)', depot: 'QuantStack/Wan2.2-I2V-A14B-GGUF', fichier: fichierHf('HighNoise/Wan2.2-I2V-A14B-HighNoise-Q4_K_S.gguf', 8_748_151_296) } }, vaeWan21, encodeurWan],
  },
]

export const familleVideo = (fichier: string) => FAMILLES_VIDEO.find((f) => f.motif.test(fichier)) ?? null

export const tailleFamille = (f: FamilleVideo) => [f.modele, ...f.composants.map((c) => c.telechargement)].reduce((n, t) => n + (t.fichier.taille ?? 0), 0)

export function imagesVideo(secondes: number, ips: number): number {
  return Math.min(241, Math.max(1, Math.round((secondes * ips) / 4) * 4 + 1))
}

export function usageVideo(fichier: string): string {
  const role = roleVideo(fichier)
  const familles = FAMILLES_VIDEO.filter((f) => f.composants.some((c) => c.role === role && c.motif.test(fichier))).map((f) => f.nom)
  if (role === 'encodeur' || role === 'vae') return `Composant : ${role === 'vae' ? 'VAE' : 'encodeur de texte'}${familles.length ? ` pour ${familles.join(', ')}` : ', ne sert pas seul'}`
  if (role === 'bruit') return `Composant : modèle « bruit fort »${familles.length ? ` pour ${familles.join(', ')}` : ''}`
  const f = familleVideo(fichier)
  if (!f) return 'Modèle de vidéos non reconnu : seuls FastWan et Wan 2.2 TI2V 5B, T2V A14B et I2V A14B sont préréglés'
  return `${f.depart === 'requise' ? 'Image vers vidéo' : f.depart === 'option' ? 'Texte ou image vers vidéo' : 'Texte vers vidéo'} · ${f.nom}${f.composants.length ? ` · demande aussi : ${f.composants.map((c) => c.telechargement.libelle).join(', ')}` : ''}`
}

export const REFLEXION_MAX = 16000
export const MESSAGES_GARDES = 4

export function appelEcrit(texte: string, noms: string[]): { nom: string; arguments: string; reste: string } | null {
  for (const motif of [/<tool_call>\s*([\s\S]*?)\s*<\/tool_call>/, /```(?:json|tool_call|tool)?\s*(\{[\s\S]*?\})\s*```/, /^\s*(\{[\s\S]*\})\s*$/]) {
    const m = motif.exec(texte)
    if (!m) continue
    try {
      const v = JSON.parse(m[1]) as { name?: unknown; arguments?: unknown; parameters?: unknown }
      const args = v.arguments ?? v.parameters ?? {}
      if (typeof v.name === 'string' && noms.includes(v.name)) return { nom: v.name, arguments: typeof args === 'string' ? args : JSON.stringify(args), reste: (texte.slice(0, m.index) + texte.slice(m.index + m[0].length)).trim() }
    } catch {}
  }
  return null
}

export function lireOutil(r: { outil?: string; outilNom?: string }, m: Morceau, appels: number): number {
  const n = appels + (m.genre === 'outil_nom' ? 1 : 0)
  if (n > 1) return n
  r.outil = (r.outil ?? '') + (m.genre === 'outil' ? m.texte : '')
  if (m.genre === 'outil_nom') r.outilNom = (r.outilNom ?? '') + m.texte
  return n
}

export function repetition(texte: string, fois = 4, min = 40, max = 400): number | null {
  for (let p = min; p <= max && p * fois <= texte.length; p++) {
    const motif = texte.slice(-p)
    if (!/\p{L}/u.test(motif)) continue
    let k = 1
    while (k < fois && texte.slice(-(k + 1) * p, -k * p) === motif) k++
    if (k === fois) return texte.length - (fois - 1) * p
  }
  return null
}

export function jetonsEstimes(messages: unknown[]): number {
  let caracteres = 0
  let images = 0
  for (const m of messages as { content?: unknown; tool_calls?: unknown }[]) {
    if (typeof m.content === 'string') caracteres += m.content.length
    else if (Array.isArray(m.content)) for (const p of m.content as { type?: string; text?: string }[]) p.type === 'image_url' ? images++ : (caracteres += p.text?.length ?? 0)
    if (m.tool_calls) caracteres += JSON.stringify(m.tool_calls).length
  }
  return Math.ceil(caracteres / 3) + images * 768
}

export function aResumer(c: Conversation, contexte: number | null, base: string): { debut: number; fin: number } | null {
  if (!contexte) return null
  const debut = resumeValide(c)?.jusque ?? 0
  const fin = c.messages.length - MESSAGES_GARDES
  if (fin - debut < 2 || jetonsEstimes(messagesOpenAi(c, {}, base)) < contexte * 0.75) return null
  return { debut, fin }
}

export function messagesResume(c: Conversation, debut: number, fin: number): unknown[] {
  const precedent = resumeValide(c)
  const echanges = c.messages.slice(debut, fin).map((m) => `${m.role === 'user' ? 'Utilisateur' : 'Assistant'} : ${[texteAvecFichiers(m), ...(m.images ?? []).map((i) => `[Image créée : ${i.invite}]`), ...(m.videos ?? []).map((v) => `[Vidéo créée : ${v.invite}]`)].filter(Boolean).join('\n\n')}`)
  return [{ role: 'user', content: [precedent ? `Résumé des échanges encore plus anciens :\n${precedent.texte}` : '', `Discussion à résumer :\n\n${echanges.join('\n\n')}`, 'Résume cette discussion pour pouvoir la poursuivre sans elle : faits, décisions, chiffres, extraits de code utiles et demandes en cours. 300 mots au plus, sans introduction.'].filter(Boolean).join('\n\n') }]
}
