export type Harnais = 'pi' | 'claude' | 'orchestre'
export type Role = 'dev' | 'review' | 'controle'
export interface RoleModele { modele: string; editeur: string }
export type RolesAtelier = Record<Role, RoleModele[]>
export type Bloc = { genre: 'texte' | 'reflexion'; texte: string } | { genre: 'outil'; id: string; nom: string; entree: string; sortie?: string; erreur?: boolean }
export interface Mesures { sortie: number; generation: number; duree?: number }
export interface Tour { role: 'user' | 'assistant'; blocs: Bloc[]; erreur?: string; debut?: number; mesures?: Mesures }
export interface Fenetre { nom: string; utilisation: number; reprise: number; statut: string }
export interface Abonnement { statut: string; fenetres: Fenetre[]; maj: number }
export interface UsageModele { entree: number; sortie: number; cache: number; cout: number; tours: number }
export interface SuiviClaude { source?: string; abonnement?: Abonnement; usage: Record<string, UsageModele> }
export type StatutTache = 'attente' | 'dev' | 'a_relire' | 'review' | 'ok' | 'a_corriger' | 'illisible' | 'correction' | 'echec' | 'fusionnee'
export interface TacheOrchestre { id: string; consigne: string; modele: string; editeur: string; tours: number; statut: StatutTache; relecteur: string | null }
export interface EtatOrchestre { taches: Record<string, TacheOrchestre>; ordre: string[]; activite: { outil: string; tache?: string; modele: string; role: string; debut: number } | null; modeles: Record<string, { roles: string[]; appels: number; duree: number }>; usageClaude: Record<string, UsageModele>; controles: { quand: number; modele: string; passe: boolean; echecs: string[] }[] }
export interface SessionAtelier { id: string; titre: string; harnais: Harnais; dossier: string; modele: string; toutAutoriser: boolean; renfort?: boolean; reprise?: string; tours: Tour[]; maj: number; suivi?: SuiviClaude }
export interface ResumeSession { id: string; titre: string; harnais: Harnais; dossier: string; maj: number }
export interface IndexAtelier { projets: string[]; sessions: ResumeSession[]; contexte: number; modelePi: string; modeleClaude: string; roles: RolesAtelier; tours: number }
export interface EtatAtelier { disponible: boolean; pi: boolean; pi_version: string; renfort_version: string; claude: string | null; moteur_texte: boolean }
export interface ModelePi { provider: string; id: string; name?: string }
export interface Flux { base: number; debutMessage?: number }
export interface Retour { fin?: boolean; arret?: boolean; reprise?: string; modeles?: ModelePi[]; modele?: ModelePi; erreur?: string; source?: string; abonnement?: Abonnement; usage?: Record<string, Ev> }
export interface ChoixModele { valeur: string; label: string }
export interface GroupeModeles { groupe: string; options: ChoixModele[] }

type Ev = Record<string, any>

export const LOCAL = 'llama.cpp'
export const INDEX_ATELIER_VIDE: IndexAtelier = { projets: [], sessions: [], contexte: 32768, modelePi: '', modeleClaude: '', roles: { dev: [], review: [], controle: [] }, tours: 2 }
export const HARNAIS: { valeur: Harnais; libelle: string }[] = [{ valeur: 'pi', libelle: 'Pi' }, { valeur: 'claude', libelle: 'Claude Code' }, { valeur: 'orchestre', libelle: 'En équipe' }]
export const ROLES: { valeur: Role; libelle: string }[] = [{ valeur: 'dev', libelle: 'Écriture' }, { valeur: 'review', libelle: 'Relecture' }, { valeur: 'controle', libelle: 'Vérification' }]
export const TOURS_ATELIER = [1, 2, 3, 4]

const EDITEURS: [RegExp, string][] = [
  [/qwen|qwq/i, 'Qwen'],
  [/mistral|ministral|devstral|codestral|magistral|mixtral/i, 'Mistral'],
  [/gemma|gemini/i, 'Google'],
  [/llama/i, 'Meta'],
  [/\bphi|phi-?\d/i, 'Microsoft'],
  [/deepseek/i, 'DeepSeek'],
  [/glm|chatglm/i, 'Zhipu'],
  [/granite/i, 'IBM'],
  [/gpt-oss/i, 'OpenAI'],
  [/nemotron/i, 'NVIDIA'],
  [/olmo/i, 'Ai2'],
  [/exaone/i, 'LG'],
  [/kimi|moonlight/i, 'Moonshot'],
  [/minimax/i, 'MiniMax'],
  [/seed-?(oss|coder)/i, 'ByteDance'],
  [/hermes/i, 'Nous'],
  [/falcon/i, 'TII'],
  [/command-?r|aya/i, 'Cohere'],
  [/smollm/i, 'Hugging Face'],
]

export const editeurDepuis = (fichier: string) => EDITEURS.find(([r]) => r.test(fichier))?.[1] ?? ''

export function basculerRole(roles: RolesAtelier, role: Role, modele: string, editeur: string): RolesAtelier {
  const liste = roles[role]
  return { ...roles, [role]: liste.some((m) => m.modele === modele) ? liste.filter((m) => m.modele !== modele) : [...liste, { modele, editeur }] }
}

export function changerEditeur(roles: RolesAtelier, modele: string, editeur: string): RolesAtelier {
  const maj = (l: RoleModele[]) => l.map((m) => (m.modele === modele ? { ...m, editeur } : m))
  return { dev: maj(roles.dev), review: maj(roles.review), controle: maj(roles.controle) }
}

export function problemeRoles(roles: RolesAtelier, locaux: string[]): string {
  const connus = (l: RoleModele[]) => l.filter((m) => locaux.includes(m.modele))
  const r = { dev: connus(roles.dev), review: connus(roles.review), controle: connus(roles.controle) }
  for (const { valeur, libelle } of ROLES) if (!r[valeur].length) return `Aucune IA de cet ordinateur pour le rôle ${libelle}.`
  const sansEditeur = [...r.dev, ...r.review, ...r.controle].find((m) => !m.editeur.trim())
  if (sansEditeur) return `Indique l’éditeur de ${sansEditeur.modele.slice(sansEditeur.modele.indexOf('/') + 1)}.`
  const seul = r.dev.find((d) => !r.review.some((x) => x.editeur.trim().toLowerCase() !== d.editeur.trim().toLowerCase()))
  return seul ? `Il faut une IA de relecture d’un autre éditeur que ${seul.editeur.trim()}.` : ''
}

export function rolesConnus(roles: RolesAtelier, locaux: string[]): RolesAtelier {
  const f = (l: RoleModele[]) => l.filter((m) => locaux.includes(m.modele))
  return { dev: f(roles.dev), review: f(roles.review), controle: f(roles.controle) }
}
export const CONTEXTES_ATELIER = [16384, 32768, 65536, 131072]
export const MODELES_CLAUDE: ChoixModele[] = [{ valeur: '', label: 'Modèle par défaut' }, { valeur: 'opus', label: 'Opus' }, { valeur: 'sonnet', label: 'Sonnet' }, { valeur: 'haiku', label: 'Haiku' }]
export const FOURNISSEURS: { variable: string; nom: string }[] = [
  { variable: 'ANTHROPIC_API_KEY', nom: 'Anthropic' },
  { variable: 'OPENAI_API_KEY', nom: 'OpenAI' },
  { variable: 'GEMINI_API_KEY', nom: 'Google Gemini' },
  { variable: 'OPENROUTER_API_KEY', nom: 'OpenRouter' },
  { variable: 'MISTRAL_API_KEY', nom: 'Mistral' },
  { variable: 'DEEPSEEK_API_KEY', nom: 'DeepSeek' },
  { variable: 'GROQ_API_KEY', nom: 'Groq' },
  { variable: 'XAI_API_KEY', nom: 'xAI' },
]

export const nomProjet = (dossier: string) => dossier.split(/[\\/]/).filter(Boolean).at(-1) ?? dossier
export const cleModele = (m: ModelePi) => `${m.provider}/${m.id}`
export const nomRouteur = (fichier: string) => fichier.replace(/\.gguf$/i, '')

export function lireCleModele(valeur: string): ModelePi | null {
  const i = valeur.indexOf('/')
  return i > 0 && i < valeur.length - 1 ? { provider: valeur.slice(0, i), id: valeur.slice(i + 1) } : null
}

export function groupesModeles(locaux: ChoixModele[], pi: ModelePi[]): GroupeModeles[] {
  const groupes: GroupeModeles[] = locaux.length ? [{ groupe: 'Sur cet ordinateur', options: locaux }] : []
  for (const m of pi) {
    if (m.provider === LOCAL) continue
    let g = groupes.find((x) => x.groupe === m.provider)
    if (!g) groupes.push((g = { groupe: m.provider, options: [] }))
    g.options.push({ valeur: cleModele(m), label: m.name ?? m.id })
  }
  return groupes
}

export function commandeModele(harnais: Harnais, valeur: string, id: string): Ev | null {
  if (harnais !== 'pi') return { type: 'control_request', request_id: id, request: { subtype: 'set_model', ...(valeur ? { model: valeur } : {}) } }
  const m = lireCleModele(valeur)
  return m ? { type: 'set_model', provider: m.provider, modelId: m.id } : null
}

export function resumerSession(index: IndexAtelier, s: SessionAtelier): IndexAtelier {
  const resume: ResumeSession = { id: s.id, titre: s.titre, harnais: s.harnais, dossier: s.dossier, maj: s.maj }
  return { ...index, sessions: [resume, ...index.sessions.filter((r) => r.id !== s.id)].sort((a, b) => b.maj - a.maj) }
}

export function commandePrompt(harnais: Harnais, texte: string, occupe: boolean): Ev {
  if (harnais !== 'pi') return { type: 'user', message: { role: 'user', content: texte } }
  return { type: 'prompt', message: texte, ...(occupe ? { streamingBehavior: 'steer' } : {}) }
}

export function commandeArret(harnais: Harnais, id: string): Ev {
  return harnais !== 'pi' ? { type: 'control_request', request_id: id, request: { subtype: 'interrupt' } } : { type: 'abort' }
}

const enCours = (tours: Tour[]): Tour => {
  const dernier = tours.at(-1)
  if (dernier?.role === 'assistant') return dernier
  const t: Tour = { role: 'assistant', blocs: [] }
  tours.push(t)
  return tours[tours.length - 1]
}

function place(t: Tour, i: number, neuf: () => Bloc): Bloc {
  while (t.blocs.length < i) t.blocs.push({ genre: 'texte', texte: '' })
  if (!t.blocs[i]) t.blocs[i] = neuf()
  return t.blocs[i]
}

function ajouter(t: Tour, i: number, genre: 'texte' | 'reflexion', texte: string) {
  const b = place(t, i, () => ({ genre, texte: '' }))
  if (b.genre === 'outil') b.entree += texte
  else b.texte += texte
}

const outil = (tours: Tour[], id: string) => {
  for (let i = tours.length - 1; i >= 0; i--) {
    const b = tours[i].blocs.find((x) => x.genre === 'outil' && x.id === id)
    if (b) return b as Extract<Bloc, { genre: 'outil' }>
  }
  return undefined
}

export function texteResultat(contenu: unknown): string {
  if (typeof contenu === 'string') return contenu
  if (Array.isArray(contenu)) return contenu.map((c) => (typeof c === 'string' ? c : c?.type === 'text' ? String(c.text ?? '') : c?.type === 'image' ? '[image]' : '')).filter(Boolean).join('\n')
  if (contenu && typeof contenu === 'object' && 'content' in contenu) return texteResultat((contenu as { content: unknown }).content)
  return contenu == null ? '' : JSON.stringify(contenu)
}

const modelePi = (m: Ev | null | undefined): ModelePi | undefined => (m?.provider && m.id && m.provider !== 'unknown' ? { provider: String(m.provider), id: String(m.id), name: m.name ? String(m.name) : undefined } : undefined)

const nombre = (v: unknown) => (typeof v === 'number' && Number.isFinite(v) && v > 0 ? v : 0)

function mesurer(t: Tour, sortie: number, generation: number) {
  t.mesures ??= { sortie: 0, generation: 0 }
  t.mesures.sortie += sortie
  t.mesures.generation += generation
}

export function vitesse(m: Mesures | undefined): number | null {
  return m && m.sortie > 0 && m.generation > 0 ? m.sortie / (m.generation / 1000) : null
}

export function texteDuree(ms: number): string {
  const s = ms / 1000
  if (s < 60) return `${s.toLocaleString('fr-FR', { maximumFractionDigits: s < 10 ? 1 : 0 })} s`
  const min = Math.floor(s / 60)
  return `${min} min ${String(Math.round(s % 60)).padStart(2, '0')}`
}

export function appliquerPi(tours: Tour[], flux: Flux, ev: Ev, maintenant = Date.now()): Retour {
  switch (ev.type) {
    case 'response':
      if (!ev.success) return ev.command === 'prompt' ? { erreur: String(ev.error ?? 'commande refusée'), fin: true } : { erreur: String(ev.error ?? 'commande refusée') }
      if (ev.command === 'get_state') return { reprise: ev.data?.sessionId, modele: modelePi(ev.data?.model) }
      if (ev.command === 'get_available_models') return { modeles: ((ev.data?.models ?? []) as Ev[]).map(modelePi).filter((m): m is ModelePi => !!m) }
      if (ev.command === 'set_model') return { modele: modelePi(ev.data) }
      return {}
    case 'message_start': {
      if (ev.message?.role !== 'assistant') return {}
      const t = enCours(tours)
      delete t.erreur
      flux.base = t.blocs.length
      flux.debutMessage = maintenant
      return {}
    }
    case 'message_update': {
      const e = ev.assistantMessageEvent ?? {}
      const t = enCours(tours)
      const i = flux.base + (e.contentIndex ?? 0)
      if (e.type === 'text_delta') ajouter(t, i, 'texte', e.delta ?? '')
      else if (e.type === 'thinking_delta') ajouter(t, i, 'reflexion', e.delta ?? '')
      else if (e.type === 'toolcall_start') {
        place(t, i, () => ({ genre: 'texte', texte: '' }))
        t.blocs[i] = { genre: 'outil', id: e.id ?? '', nom: e.toolName ?? '', entree: '' }
      } else if (e.type === 'toolcall_delta') {
        const b = place(t, i, () => ({ genre: 'outil', id: '', nom: '', entree: '' }))
        if (b.genre === 'outil') b.entree += e.delta ?? ''
      } else if (e.type === 'toolcall_end' && e.toolCall) t.blocs[i] = { genre: 'outil', id: e.toolCall.id, nom: e.toolCall.name, entree: JSON.stringify(e.toolCall.arguments ?? {}) }
      return {}
    }
    case 'message_end': {
      const m = ev.message
      if (m?.role !== 'assistant') return {}
      const t = enCours(tours)
      ;((m.content ?? []) as Ev[]).forEach((c, j) => {
        const i = flux.base + j
        if (c.type === 'text') t.blocs[i] = { genre: 'texte', texte: c.text ?? '' }
        else if (c.type === 'thinking') t.blocs[i] = { genre: 'reflexion', texte: c.thinking ?? '' }
        else if (c.type === 'toolCall') {
          const avant = outil(tours, c.id)
          t.blocs[i] = { genre: 'outil', id: c.id, nom: c.name, entree: JSON.stringify(c.arguments ?? {}), ...(avant?.sortie !== undefined ? { sortie: avant.sortie, erreur: avant.erreur } : {}) }
        }
      })
      mesurer(t, nombre(m.usage?.output), nombre(m.durationMs) || (flux.debutMessage ? nombre(maintenant - flux.debutMessage) : 0))
      flux.debutMessage = undefined
      if (m.stopReason === 'error') t.erreur = String(m.errorMessage ?? 'erreur du modèle')
      else if (m.stopReason === 'aborted') t.erreur = 'Arrêté.'
      return {}
    }
    case 'tool_execution_end': {
      const b = outil(tours, ev.toolCallId)
      if (b) Object.assign(b, { sortie: texteResultat(ev.result), erreur: !!ev.isError })
      return {}
    }
    case 'agent_settled':
      return { fin: true }
    default:
      return {}
  }
}

export function appliquerClaude(tours: Tour[], flux: Flux, ev: Ev, maintenant = Date.now()): Retour {
  switch (ev.type) {
    case 'system':
      return ev.subtype === 'init' ? { reprise: ev.session_id, modele: ev.model ? { provider: 'anthropic', id: String(ev.model) } : undefined, source: ev.apiKeySource ? String(ev.apiKeySource) : undefined } : {}
    case 'rate_limit_event':
      return { abonnement: lireAbonnement(ev.rate_limit_info, maintenant) }
    case 'stream_event': {
      const e = ev.event ?? {}
      const t = enCours(tours)
      if (e.type === 'message_start') {
        delete t.erreur
        flux.base = t.blocs.length
      } else if (e.type === 'content_block_start') {
        const cb = e.content_block ?? {}
        const i = flux.base + (e.index ?? 0)
        place(t, i, () => ({ genre: 'texte', texte: '' }))
        t.blocs[i] = cb.type === 'tool_use' ? { genre: 'outil', id: cb.id ?? '', nom: cb.name ?? '', entree: '' } : { genre: cb.type === 'thinking' ? 'reflexion' : 'texte', texte: cb.text ?? cb.thinking ?? '' }
      } else if (e.type === 'content_block_delta') {
        const d = e.delta ?? {}
        const i = flux.base + (e.index ?? 0)
        if (d.type === 'text_delta') ajouter(t, i, 'texte', d.text ?? '')
        else if (d.type === 'thinking_delta') ajouter(t, i, 'reflexion', d.thinking ?? '')
        else if (d.type === 'input_json_delta') {
          const b = place(t, i, () => ({ genre: 'outil', id: '', nom: '', entree: '' }))
          if (b.genre === 'outil') b.entree += d.partial_json ?? ''
        }
      }
      return {}
    }
    case 'assistant': {
      const t = enCours(tours)
      for (const c of (ev.message?.content ?? []) as Ev[]) {
        if (c.type === 'tool_use') {
          const b = outil(tours, c.id)
          if (b) b.entree = JSON.stringify(c.input ?? {})
          else t.blocs.push({ genre: 'outil', id: c.id, nom: c.name, entree: JSON.stringify(c.input ?? {}) })
        } else if (c.type === 'text' && c.text && !t.blocs.some((b) => b.genre === 'texte' && b.texte === c.text)) t.blocs.push({ genre: 'texte', texte: c.text })
      }
      return {}
    }
    case 'user': {
      const contenu = ev.message?.content
      if (!Array.isArray(contenu)) return {}
      for (const c of contenu as Ev[]) {
        if (c.type !== 'tool_result') continue
        const b = outil(tours, c.tool_use_id)
        if (b) Object.assign(b, { sortie: texteResultat(c.content), erreur: !!c.is_error })
      }
      return {}
    }
    case 'result': {
      const erreur = ev.is_error ? String(ev.result || ev.subtype || 'erreur de Claude Code') : undefined
      const t = enCours(tours)
      if (erreur) t.erreur = erreur
      mesurer(t, nombre(ev.usage?.output_tokens), nombre(ev.duration_api_ms))
      return ev.modelUsage && typeof ev.modelUsage === 'object' ? { fin: true, usage: ev.modelUsage } : { fin: true }
    }
    default:
      return {}
  }
}

export function appliquer(harnais: Harnais, tours: Tour[], flux: Flux, ev: Ev, maintenant = Date.now()): Retour {
  if (ev.type === 'estompe_fin') {
    const erreurs = String(ev.erreurs ?? '').trim()
    return { fin: true, arret: true, erreur: ev.code !== 0 && erreurs ? erreurs : undefined }
  }
  return harnais === 'pi' ? appliquerPi(tours, flux, ev, maintenant) : appliquerClaude(tours, flux, ev, maintenant)
}

export function terminerTour(tours: Tour[], maintenant = Date.now()) {
  const t = tours.at(-1)
  if (t?.role !== 'assistant' || t.debut === undefined) return
  t.mesures ??= { sortie: 0, generation: 0 }
  t.mesures.duree = Math.max(0, maintenant - t.debut)
}

export function resumeOutil(b: Extract<Bloc, { genre: 'outil' }>): string {
  let args: Ev = {}
  try {
    args = JSON.parse(b.entree || '{}')
  } catch {
    return b.entree.slice(0, 120)
  }
  const v = args.command ?? args.file_path ?? args.path ?? args.pattern ?? args.url ?? args.query ?? args.description
  return typeof v === 'string' ? v.replace(/\s+/g, ' ').slice(0, 160) : ''
}

export function lireAbonnement(info: Ev | undefined, maintenant = Date.now()): Abonnement {
  const fenetres = Object.entries((info?.unifiedWindows ?? {}) as Record<string, Ev>).map(([nom, f]) => ({ nom, utilisation: nombre(f.utilization), reprise: nombre(f.resetsAt) * 1000, statut: String(f.status ?? '') }))
  return { statut: String(info?.status ?? ''), fenetres, maj: maintenant }
}

export function ajouterUsage(cumul: Record<string, UsageModele>, usage: Record<string, Ev> | undefined): Record<string, UsageModele> {
  for (const [modele, u] of Object.entries(usage ?? {})) {
    const c = (cumul[modele] ??= { entree: 0, sortie: 0, cache: 0, cout: 0, tours: 0 })
    c.entree += nombre(u.inputTokens)
    c.sortie += nombre(u.outputTokens)
    c.cache += nombre(u.cacheReadInputTokens) + nombre(u.cacheCreationInputTokens)
    c.cout += typeof u.costUSD === 'number' ? u.costUSD : 0
    c.tours += 1
  }
  return cumul
}

const FENETRES: Record<string, string> = { five_hour: '5 heures', seven_day: '7 jours', seven_day_opus: '7 jours (Opus)', seven_day_sonnet: '7 jours (Sonnet)' }
export const libelleFenetre = (nom: string) => FENETRES[nom] ?? nom.replace(/_/g, ' ')

export function nomModele(modele: string): string {
  const claude = /^claude-(opus|sonnet|haiku|fable)-(\d+)-(\d+)/i.exec(modele)
  if (claude) return `${claude[1][0].toUpperCase()}${claude[1].slice(1)} ${claude[2]}.${claude[3]}`
  if (modele === 'claude/haiku') return 'Haiku'
  return modele.slice(modele.indexOf('/') + 1)
}

export const STATUTS: Record<StatutTache, { libelle: string; ton: 'neutre' | 'ok' | 'attention' | 'danger' | 'info' | 'rose' }> = {
  attente: { libelle: 'En attente', ton: 'neutre' },
  dev: { libelle: 'En écriture', ton: 'rose' },
  a_relire: { libelle: 'À relire', ton: 'info' },
  review: { libelle: 'En relecture', ton: 'rose' },
  ok: { libelle: 'Validée', ton: 'ok' },
  a_corriger: { libelle: 'À corriger', ton: 'attention' },
  illisible: { libelle: 'Relecture illisible', ton: 'attention' },
  correction: { libelle: 'En correction', ton: 'rose' },
  echec: { libelle: 'Échec', ton: 'danger' },
  fusionnee: { libelle: 'Fusionnée', ton: 'ok' },
}

export function avancement(etat: EtatOrchestre | null) {
  const taches = (etat?.ordre ?? []).map((id) => etat?.taches[id]).filter((t): t is TacheOrchestre => !!t)
  const compte = (...s: StatutTache[]) => taches.filter((t) => s.includes(t.statut)).length
  return { taches, total: taches.length, validees: compte('ok', 'fusionnee'), enCours: compte('dev', 'review', 'correction', 'attente', 'a_relire'), aCorriger: compte('a_corriger', 'illisible'), echecs: compte('echec') }
}

const ACTIONS: Record<string, string> = { developper: 'code', corriger: 'corrige', relire: 'relit', controler: 'lance les contrôles' }
export function texteActivite(a: NonNullable<EtatOrchestre['activite']>): string {
  return `${nomModele(a.modele)} ${ACTIONS[a.outil] ?? a.outil}${a.tache ? ` ${a.tache}` : ''}`
}
