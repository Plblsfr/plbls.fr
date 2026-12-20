import { spawn } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { isAbsolute, join, normalize, sep } from 'node:path'
import { createInterface } from 'node:readline'
import { pathToFileURL } from 'node:url'

export const HAIKU = 'claude/haiku'
const DUREE_TACHE = 30 * 60 * 1000
const SORTIE_MAX = 6000
const DIFF_MAX = 60000

const REGLES_DEV = 'Tu es un développeur. Tu fais seulement la tâche demandée, sans rien modifier d’autre. Lis un fichier avant de le modifier. Termine par un résumé de deux ou trois lignes de ce que tu as changé.'
const REGLES_REVIEW = 'Tu es relecteur de code. Tu ne modifies aucun fichier. Tu vérifies que le diff fait la tâche demandée, sans bug, sans oubli ni changement hors sujet. Ta dernière ligne est exactement « VERDICT: OK » ou « VERDICT: A_CORRIGER », précédée de tes remarques numérotées si tu demandes des corrections.'
const REGLES_CONTROLE = 'Tu lances les contrôles du projet (compilation, lint, tests) et tu rapportes les échecs. Tu ne modifies aucun fichier. Pour chaque échec, une ligne « ECHEC: <commande> : <fichier:ligne si connu> <erreur en une phrase> ». Si tout passe, ta dernière ligne est « TOUT_PASSE ».'

export const idValide = (id) => typeof id === 'string' && /^[a-z0-9][a-z0-9-]{0,23}$/.test(id)

export function cheminRelatif(f) {
  if (typeof f !== 'string' || !f || isAbsolute(f) || /^[a-zA-Z]:/.test(f)) return null
  const n = normalize(f)
  return n === '..' || n.startsWith(`..${sep}`) || n.split(/[\\/]/).includes('..') ? null : n
}

export const jetons = (octets) => Math.ceil(octets / 3)
export const budget = (contexte) => Math.floor(contexte * 0.4)

export function editeurDev(config, modele) {
  if (modele === HAIKU) return 'Anthropic'
  return config.roles.dev.find((m) => m.modele === modele)?.editeur ?? null
}

export function relecteursPermis(config, editeur) {
  return config.roles.review.filter((m) => m.editeur.toLowerCase() !== String(editeur).toLowerCase())
}

export function lireVerdict(texte) {
  const m = [...String(texte).matchAll(/VERDICT\s*:\s*(OK|A[_ ]CORRIGER)/gi)].at(-1)
  return m ? (m[1].toUpperCase() === 'OK' ? 'ok' : 'a_corriger') : 'illisible'
}

export function lireControle(texte) {
  const echecs = String(texte).split(/\r?\n/).map((l) => l.trim()).filter((l) => /^ECHEC\s*:/i.test(l)).map((l) => l.replace(/^ECHEC\s*:\s*/i, ''))
  return { passe: !echecs.length && /TOUT_PASSE/.test(texte), echecs }
}

export function ajouterUsage(cumul, modelUsage) {
  for (const [modele, u] of Object.entries(modelUsage ?? {})) {
    const c = (cumul[modele] ??= { entree: 0, sortie: 0, cache: 0, cout: 0, tours: 0 })
    c.entree += u.inputTokens ?? 0
    c.sortie += u.outputTokens ?? 0
    c.cache += (u.cacheReadInputTokens ?? 0) + (u.cacheCreationInputTokens ?? 0)
    c.cout += u.costUSD ?? 0
    c.tours += 1
  }
  return cumul
}

export const couper = (t, max = SORTIE_MAX) => (t.length > max ? `${t.slice(0, max)}\n[… ${t.length - max} caractères coupés]` : t)

function lancer(commande, args, { cwd, entree, env } = {}) {
  return new Promise((resolve) => {
    let sortie = ''
    let erreurs = ''
    const enfant = spawn(commande, args, { cwd, env: { ...process.env, ...env }, windowsHide: true })
    const minuterie = setTimeout(() => enfant.kill(), DUREE_TACHE)
    enfant.stdout.on('data', (d) => (sortie += d))
    enfant.stderr.on('data', (d) => (erreurs = (erreurs + d).slice(-4000)))
    enfant.on('error', (e) => {
      clearTimeout(minuterie)
      resolve({ code: -1, sortie, erreurs: String(e.message) })
    })
    enfant.on('close', (code) => {
      clearTimeout(minuterie)
      resolve({ code, sortie, erreurs })
    })
    if (entree !== undefined) enfant.stdin.end(entree)
    else enfant.stdin.end()
  })
}

async function git(cwd, ...args) {
  const r = await lancer('git', args, { cwd })
  if (r.code !== 0) throw new Error(`git ${args[0]} : ${r.erreurs.trim() || r.sortie.trim()}`)
  return r.sortie.trim()
}

export class Orchestre {
  constructor(config) {
    this.config = config
    this.fichierEtat = join(config.dossierTaches, 'etat.json')
    const lu = existsSync(this.fichierEtat) ? JSON.parse(readFileSync(this.fichierEtat, 'utf8')) : {}
    this.etat = { taches: {}, ordre: [], modeles: {}, usageClaude: {}, controles: [], ...lu, activite: null }
    this.file = Promise.resolve()
  }

  enregistrer() {
    writeFileSync(this.fichierEtat, JSON.stringify(this.etat, null, 2))
  }

  async suivre(activite, f) {
    const debut = Date.now()
    this.etat.activite = { ...activite, debut }
    if (activite.tache) this.etat.taches[activite.tache].statut = activite.statut
    this.enregistrer()
    try {
      return await f()
    } finally {
      const m = (this.etat.modeles[activite.modele] ??= { roles: [], appels: 0, duree: 0 })
      if (!m.roles.includes(activite.role)) m.roles.push(activite.role)
      m.appels += 1
      m.duree += Date.now() - debut
      this.etat.activite = null
      this.enregistrer()
    }
  }

  enFile(f) {
    const r = this.file.then(f, f)
    this.file = r.catch(() => {})
    return r
  }

  async pi(cwd, modele, regles, consigne, outils) {
    mkdirSync(join(this.config.dossierTaches, 'consignes'), { recursive: true })
    const fichier = join(this.config.dossierTaches, 'consignes', `${Date.now()}.md`)
    writeFileSync(fichier, consigne)
    const args = [this.config.pi, '-p', '--no-session', '--mode', 'text', '--model', modele, '--append-system-prompt', regles]
    for (const e of this.config.renforts ?? []) args.push('--extension', e)
    if (outils) args.push('--tools', outils)
    args.push(`@${fichier}`, 'Fais ce que demande le fichier joint.')
    return lancer(this.config.node, args, { cwd })
  }

  async executer(tache, consigne, statut) {
    return this.suivre({ outil: statut === 'correction' ? 'corriger' : 'developper', tache: tache.id, modele: tache.modele, role: 'dev', statut }, async () => {
      if (tache.modele !== HAIKU) return this.pi(tache.chemin, tache.modele, REGLES_DEV, consigne)
      const r = await lancer('claude', ['-p', '--model', 'haiku', '--output-format', 'json', '--permission-mode', 'acceptEdits', '--allowedTools', 'Read,Edit,Write,Glob,Grep', '--strict-mcp-config', '--append-system-prompt', REGLES_DEV], { cwd: tache.chemin, entree: consigne })
      try {
        const j = JSON.parse(r.sortie)
        ajouterUsage(this.etat.usageClaude, j.modelUsage)
        return { ...r, sortie: String(j.result ?? '') }
      } catch {
        return r
      }
    })
  }

  async valider(tache, message) {
    await git(tache.chemin, 'add', '-A')
    const change = (await git(tache.chemin, 'status', '--porcelain')) !== ''
    if (change) await git(tache.chemin, 'commit', '-q', '--no-verify', '-m', message)
    return git(tache.chemin, 'diff', '--stat', `${tache.base}..HEAD`)
  }

  modeles() {
    const c = this.config
    const ligne = (m) => `- ${m.modele} (éditeur : ${m.editeur})`
    return [
      `Contexte des modèles locaux : ${c.contexte} jetons ; une tâche (consigne + fichiers listés) ne doit pas dépasser ${budget(c.contexte)} jetons estimés (octets / 3).`,
      `Tours de correction par tâche : ${c.tours}.`,
      'Dev :', ...c.roles.dev.map(ligne), `- ${HAIKU} (éditeur : Anthropic) : pour une petite tâche trop difficile pour un local`,
      'Review :', ...c.roles.review.map(ligne),
      'Contrôle :', ...c.roles.controle.map(ligne),
    ].join('\n')
  }

  verifierTache(t) {
    if (!idValide(t?.id)) return `identifiant « ${t?.id} » refusé : minuscules, chiffres et tirets, 24 caractères au plus`
    if (this.etat.taches[t.id]) return `la tâche ${t.id} existe déjà : choisis un nouvel identifiant`
    if (typeof t.consigne !== 'string' || !t.consigne.trim()) return `tâche ${t.id} : consigne vide`
    if (!editeurDev(this.config, t.modele)) return `tâche ${t.id} : ${t.modele} n’a pas le rôle dev`
    if (!Array.isArray(t.fichiers)) return `tâche ${t.id} : fichiers doit être une liste`
    let octets = Buffer.byteLength(t.consigne)
    for (const f of t.fichiers) {
      const r = cheminRelatif(f)
      if (!r) return `tâche ${t.id} : chemin refusé ${f}`
      const p = join(this.config.projet, r)
      if (existsSync(p) && statSync(p).isFile()) octets += statSync(p).size
    }
    const max = budget(this.config.contexte)
    if (jetons(octets) > max) return `tâche ${t.id} trop grosse : ${jetons(octets)} jetons estimés pour ${max} permis. Découpe-la.`
    return null
  }

  async developper({ taches }) {
    if (!Array.isArray(taches) || !taches.length) throw new Error('taches : liste vide')
    const refus = taches.map((t) => this.verifierTache(t)).filter(Boolean)
    if (new Set(taches.map((t) => t.id)).size !== taches.length) refus.push('identifiants en double')
    if (refus.length) throw new Error(refus.join('\n'))
    const base = await git(this.config.projet, 'rev-parse', 'HEAD')
    const rapports = []
    for (const t of taches) {
      const branche = `${this.config.branche}-${t.id}`
      const chemin = join(this.config.dossierTaches, 'taches', t.id)
      await git(this.config.projet, 'worktree', 'add', '-q', '-b', branche, chemin, base)
      const tache = { id: t.id, consigne: t.consigne, fichiers: t.fichiers, modele: t.modele, editeur: editeurDev(this.config, t.modele), branche, chemin, base, tours: 0, verdict: null, statut: 'attente', relecteur: null }
      this.etat.taches[t.id] = tache
      this.etat.ordre.push(t.id)
      this.enregistrer()
    }
    for (const t of taches) {
      const tache = this.etat.taches[t.id]
      const { branche } = tache
      const consigne = `${t.consigne}\n\nFichiers concernés :\n${t.fichiers.map((f) => `- ${f}`).join('\n') || '- (à créer selon la consigne)'}`
      const r = await this.executer(tache, consigne, 'dev')
      const stat = await this.valider(tache, `atelier(${t.id}) : ${t.consigne.split('\n')[0].slice(0, 60)}`)
      tache.statut = r.code === 0 ? 'a_relire' : 'echec'
      this.enregistrer()
      rapports.push(`## ${t.id} (${t.modele}) — branche ${branche}\n${r.code === 0 ? '' : `Échec du dev (code ${r.code}) : ${couper(r.erreurs, 800)}\n`}${stat || 'Aucun fichier modifié.'}\n${couper(r.sortie.trim(), 1500)}`)
    }
    return rapports.join('\n\n')
  }

  async relire({ taches }) {
    if (!Array.isArray(taches) || !taches.length) throw new Error('taches : liste vide')
    const refus = []
    for (const { id, modele } of taches) {
      const t = this.etat.taches[id]
      if (!t) refus.push(`tâche inconnue : ${id}`)
      else if (!relecteursPermis(this.config, t.editeur).some((m) => m.modele === modele)) refus.push(`${id} : ${modele} ne peut pas relire du code de ${t.editeur} (rôle review et autre éditeur exigés)`)
    }
    if (refus.length) throw new Error(refus.join('\n'))
    const rapports = []
    for (const { id, modele } of taches) {
      const t = this.etat.taches[id]
      const diff = await git(t.chemin, 'diff', `${t.base}..HEAD`)
      if (!diff) {
        t.verdict = 'a_corriger'
        t.statut = 'a_corriger'
        this.enregistrer()
        rapports.push(`## ${id}\nVerdict : a_corriger\nLe dev n’a rien modifié.`)
        continue
      }
      const consigne = `Tâche demandée au développeur :\n${t.consigne}\n\nDiff à relire :\n\`\`\`diff\n${couper(diff, DIFF_MAX)}\n\`\`\``
      t.relecteur = modele
      const r = await this.suivre({ outil: 'relire', tache: id, modele, role: 'review', statut: 'review' }, () => this.pi(t.chemin, modele, REGLES_REVIEW, consigne, 'read,grep,find,ls'))
      t.verdict = r.code === 0 ? lireVerdict(r.sortie) : 'illisible'
      t.statut = t.verdict
      t.remarques = couper(r.sortie.trim(), 3000)
      this.enregistrer()
      rapports.push(`## ${id} relu par ${modele}\nVerdict : ${t.verdict}\n${r.code === 0 ? t.remarques : `Échec de la review : ${couper(r.erreurs, 800)}`}`)
    }
    return rapports.join('\n\n')
  }

  async corriger({ taches }) {
    if (!Array.isArray(taches) || !taches.length) throw new Error('taches : liste vide')
    const refus = []
    for (const { id } of taches) {
      const t = this.etat.taches[id]
      if (!t) refus.push(`tâche inconnue : ${id}`)
      else if (t.tours >= this.config.tours) refus.push(`${id} : ${this.config.tours} tours de correction déjà faits. À toi de trancher : redécoupe-la en nouvelles tâches, confie-la à ${HAIKU}, ou abandonne-la.`)
    }
    if (refus.length) throw new Error(refus.join('\n'))
    const rapports = []
    for (const { id, remarques } of taches) {
      const t = this.etat.taches[id]
      t.tours += 1
      this.enregistrer()
      const consigne = `Tâche :\n${t.consigne}\n\nLe relecteur demande ces corrections :\n${remarques || t.remarques || ''}\n\nCorrige seulement ce qui est demandé.`
      const r = await this.executer(t, consigne, 'correction')
      const stat = await this.valider(t, `atelier(${id}) : corrections, tour ${t.tours}`)
      t.statut = 'a_relire'
      this.enregistrer()
      rapports.push(`## ${id} — tour ${t.tours}/${this.config.tours}\n${stat}\n${couper(r.sortie.trim(), 1500)}`)
    }
    return rapports.join('\n\n')
  }

  async controler({ commandes, modele }) {
    const m = modele ? this.config.roles.controle.find((x) => x.modele === modele) : this.config.roles.controle[0]
    if (!m) throw new Error('aucun modèle de contrôle configuré pour ce choix')
    if ((await git(this.config.projet, 'status', '--porcelain')) !== '') throw new Error('la branche principale a des modifications non commitées : l’intégrateur doit commiter avant le contrôle')
    const consigne = `Contrôles à lancer : ${commandes?.trim() || 'trouve les commandes de build, lint et tests du projet (README, AGENTS.md, justfile, package.json, Cargo.toml) et lance celles qui concernent les fichiers modifiés depuis la base de la session.'}`
    const r = await this.suivre({ outil: 'controler', modele: m.modele, role: 'controle' }, () => this.pi(this.config.projet, m.modele, REGLES_CONTROLE, consigne, 'read,bash,grep,find,ls'))
    await git(this.config.projet, 'reset', '-q', '--hard', 'HEAD')
    await git(this.config.projet, 'clean', '-q', '-fd')
    const c = lireControle(r.sortie)
    this.etat.controles = [...this.etat.controles, { quand: Date.now(), modele: m.modele, passe: c.passe, echecs: c.echecs }].slice(-10)
    this.enregistrer()
    return `${c.passe ? 'Tous les contrôles passent.' : c.echecs.length ? `${c.echecs.length} échec(s) :\n${c.echecs.map((e) => `- ${e}`).join('\n')}` : 'Résultat du contrôle illisible.'}\n\nSortie du contrôle (${m.modele}) :\n${couper(r.sortie.trim(), 3000)}`
  }

  async terminer() {
    const faites = []
    for (const t of Object.values(this.etat.taches)) {
      if (existsSync(t.chemin)) await git(this.config.projet, 'worktree', 'remove', '--force', t.chemin).catch(() => {})
      const fusionnee = await lancer('git', ['merge-base', '--is-ancestor', t.branche, 'HEAD'], { cwd: this.config.projet })
      if (fusionnee.code === 0) await git(this.config.projet, 'branch', '-q', '-D', t.branche).catch(() => {})
      if (fusionnee.code === 0) t.statut = 'fusionnee'
      faites.push(`${t.id} : ${fusionnee.code === 0 ? 'fusionnée, branche supprimée' : `non fusionnée, branche ${t.branche} gardée`}`)
    }
    this.enregistrer()
    return faites.join('\n') || 'Aucune tâche.'
  }
}

const listeTaches = (proprietes, requis) => ({ type: 'object', properties: { taches: { type: 'array', items: { type: 'object', properties: proprietes, required: requis } } }, required: ['taches'] })

export const OUTILS = [
  { name: 'modeles', description: 'Liste les modèles par rôle (dev, review, contrôle), leur éditeur, le contexte et la taille maximale d’une tâche.', inputSchema: { type: 'object', properties: {} } },
  {
    name: 'developper',
    description: 'Confie un lot de petites tâches de dev, exécutées une par une, chacune dans son worktree et sa branche partant de la branche de session. Renvoie pour chaque tâche le diff --stat et le résumé du dev.',
    inputSchema: listeTaches({ id: { type: 'string', description: 'identifiant court et nouveau : t1, t2-api…' }, consigne: { type: 'string', description: 'consigne complète et autonome : le modèle ne connaît rien d’autre' }, fichiers: { type: 'array', items: { type: 'string' }, description: 'chemins relatifs à lire ou modifier' }, modele: { type: 'string', description: 'un modèle du rôle dev' } }, ['id', 'consigne', 'fichiers', 'modele']),
  },
  { name: 'relire', description: 'Fait relire un lot de tâches par des modèles locaux de review, d’un autre éditeur que le dev. Verdict ok, a_corriger ou illisible, avec remarques.', inputSchema: listeTaches({ id: { type: 'string' }, modele: { type: 'string', description: 'un modèle du rôle review' } }, ['id', 'modele']) },
  { name: 'corriger', description: 'Renvoie des tâches au même dev avec les remarques de review. Refusé au-delà du nombre de tours permis.', inputSchema: listeTaches({ id: { type: 'string' }, remarques: { type: 'string', description: 'facultatif : remarques à corriger, sinon celles de la dernière review' } }, ['id']) },
  { name: 'controler', description: 'Un modèle local lance build, lint et tests sur la branche de session (commitée) et rapporte les échecs, sans rien modifier.', inputSchema: { type: 'object', properties: { commandes: { type: 'string', description: 'commandes à lancer, si tu les connais' }, modele: { type: 'string' } } } },
  { name: 'terminer', description: 'Retire les worktrees des tâches et supprime les branches de tâche déjà fusionnées.', inputSchema: { type: 'object', properties: {} } },
]

export async function servir(orchestre, entree = process.stdin, ecrire = (o) => process.stdout.write(`${JSON.stringify(o)}\n`)) {
  const lignes = createInterface({ input: entree })
  for await (const ligne of lignes) {
    let m
    try {
      m = JSON.parse(ligne)
    } catch {
      continue
    }
    if (m.id === undefined) continue
    if (m.method === 'initialize') ecrire({ jsonrpc: '2.0', id: m.id, result: { protocolVersion: m.params?.protocolVersion ?? '2025-06-18', capabilities: { tools: {} }, serverInfo: { name: 'estompe-atelier', version: '1' } } })
    else if (m.method === 'tools/list') ecrire({ jsonrpc: '2.0', id: m.id, result: { tools: OUTILS } })
    else if (m.method === 'ping') ecrire({ jsonrpc: '2.0', id: m.id, result: {} })
    else if (m.method === 'tools/call') {
      const { name, arguments: args = {} } = m.params ?? {}
      const outil = OUTILS.some((o) => o.name === name) ? orchestre[name] : null
      orchestre
        .enFile(() => (outil ? outil.call(orchestre, args) : Promise.reject(new Error(`outil inconnu : ${name}`))))
        .then(
          (texte) => ecrire({ jsonrpc: '2.0', id: m.id, result: { content: [{ type: 'text', text: texte }] } }),
          (e) => ecrire({ jsonrpc: '2.0', id: m.id, result: { content: [{ type: 'text', text: String(e?.message ?? e) }], isError: true } }),
        )
    } else ecrire({ jsonrpc: '2.0', id: m.id, error: { code: -32601, message: `méthode inconnue : ${m.method}` } })
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const config = JSON.parse(readFileSync(process.argv[2], 'utf8'))
  mkdirSync(config.dossierTaches, { recursive: true })
  servir(new Orchestre(config))
}
