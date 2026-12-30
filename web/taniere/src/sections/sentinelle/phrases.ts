import { pluriel } from '@plbls/ui-svelte'
import { ACTIONS } from '../../lib/acces.svelte'
import type { Anomalie, Filtres, Ligne } from './api'

const NOMS: Record<string, string> = { regie: 'Régie', vps: 'VPS' }
export const nomService = (source: string) => NOMS[source] ?? source.charAt(0).toUpperCase() + source.slice(1)

export const quand = (date: string | number) => new Date(date).toLocaleString('fr-FR', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit', second: '2-digit' })

export const PAR_ADRESSE = ['refused', 'scan', 'password_ip', 'ssh']
const DU_SERVICE = ['crash', 'errors', 'silence']
const PAR_TYPE: Record<string, string> = { password: 'connexion', password_ip: 'connexion', new_ip: 'connexion', credential: 'connexion', vps: 'vps', ssh: 'vps' }

export const filtresDe = (a: Anomalie): Filtres => ({
  kind: PAR_TYPE[a.rule],
  source: DU_SERVICE.includes(a.rule) ? a.subject : undefined,
  level: a.rule === 'crash' || a.rule === 'errors' ? 'ERROR' : a.rule === 'vps' ? 'WARN' : undefined,
  ip: PAR_ADRESSE.includes(a.rule) ? a.subject : undefined,
  user: a.account ? a.subject : undefined,
})

export const moment = (a: Anomalie) => (a.once ? `Le ${quand(a.last)}` : a.active ? `En cours depuis le ${quand(a.since)}` : `Terminé, dernière fois le ${quand(a.last)}`)

export const titre = (anomalies: Anomalie[]) => {
  const n = anomalies.filter((a) => a.active && !a.once).length
  return n ? `${pluriel(n, 'anomalie')} en cours` : 'Rien d’anormal'
}

const heure = (date: string) => new Date(date).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit', second: '2-digit' })
const jour = (date: string | number | Date) => new Date(date).toLocaleDateString('fr-FR', { weekday: 'long', day: 'numeric', month: 'long' })
const majuscule = (t: string) => t.charAt(0).toUpperCase() + t.slice(1)

export function parJour(lignes: Ligne[], maintenant = new Date()) {
  const hier = new Date(maintenant.getFullYear(), maintenant.getMonth(), maintenant.getDate() - 1)
  const groupes: { titre: string; lignes: { heure: string; l: Ligne }[] }[] = []
  for (const l of lignes) {
    const j = jour(l.at)
    const titre = j === jour(maintenant) ? 'Aujourd’hui' : j === jour(hier) ? 'Hier' : majuscule(j)
    if (groupes.at(-1)?.titre !== titre) groupes.push({ titre, lignes: [] })
    groupes.at(-1)!.lignes.push({ heure: heure(l.at), l })
  }
  return groupes
}

const MOYENS: Record<string, string> = { password: 'mot de passe', publickey: 'clé SSH', 'keyboard-interactive/pam': 'mot de passe ou code' }
const ERREURS: Record<string, string> = { invalid_user_credentials: 'mot de passe faux', user_not_found: 'compte inconnu', user_disabled: 'compte désactivé', user_temporarily_disabled: 'compte bloqué un moment' }
const REPONSES: Record<number, string> = { 401: 'connexion requise', 403: 'accès refusé', 404: 'page introuvable', 429: 'trop de demandes' }
const reponse = (s: number) => REPONSES[s] ?? (s >= 500 ? 'erreur du service' : s >= 400 ? 'demande refusée' : 'réussie')
const millisecondes = (n: number) => `${n.toLocaleString('fr-FR')} ms`

const TAILSCALE = /^(100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.|fd7a:115c:a1e0:)/i
export const privee = (ip: string) => TAILSCALE.test(ip) || /^(0|10|127|169\.254|192\.168|172\.(1[6-9]|2\d|3[01]))\.|^(::|f)/i.test(ip)
const provenance = (l: Ligne, appareil?: string) => {
  if (!l.ip) return ''
  const prive = TAILSCALE.test(l.ip)
  return `depuis ${appareil ?? l.ip}${prive ? ' (Tailscale)' : ''}`
}

function duree(l: Ligne) {
  const minutes = Math.floor((Date.parse(l.ended_at!) - Date.parse(l.at)) / 60_000)
  if (minutes < 1) return 'moins d’une minute'
  return minutes < 60 ? pluriel(minutes, 'minute') : `${Math.floor(minutes / 60)} h ${String(minutes % 60).padStart(2, '0')}`
}

export interface Lecture { titre: string; faits: string[]; etat?: { ton: 'ok' | 'attention'; nom: string }; note?: string; champs: [string, string][] }

const LUS = ['genre', 'objet', 'cible', 'session']
const NOMS_CHAMPS: Record<string, string> = {
  methode: 'Moyen', cle: 'Clé SSH', appareil: 'Appareil', client: 'Application', erreur: 'Raison', programme: 'Programme', vers: 'En tant que', dossier: 'Dossier',
  nombre: 'Nombre', adresses: 'Adresses', principales: 'Principales', compte_vise: 'Compte visé', filtres: 'Filtres',
}

export function lire(l: Ligne, nomCompte: (sub: string) => string = (s) => s): Lecture {
  const d = Object.fromEntries(Object.entries(l.details ?? {}).filter(([, v]) => v !== null).map(([k, v]) => [k, typeof v === 'object' ? JSON.stringify(v) : String(v)])) as Partial<Record<string, string>>
  const compte = l.user ? nomCompte(l.user) : ''
  const vue: Lecture = { titre: majuscule(l.message), faits: [], champs: [] }
  const traduits: Partial<Record<string, string>> = { ...d, methode: MOYENS[d.methode ?? ''] ?? d.methode, erreur: ERREURS[d.erreur ?? ''] ?? d.erreur, compte_vise: d.compte_vise && nomCompte(d.compte_vise) }

  if (l.target === 'requete') {
    vue.titre = `${l.method} ${l.path}`
    vue.faits = [l.status === null ? '' : `${majuscule(reponse(l.status))} (${l.status})`, l.duration_ms === null ? '' : millisecondes(l.duration_ms), compte]
  } else if (l.target === 'vps') {
    if (d.genre === 'ssh') {
      vue.titre = `Connexion SSH de ${d.objet}`
      vue.faits = [provenance(l, d.appareil), traduits.methode ? `par ${traduits.methode}` : '', l.ended_at ? `pendant ${duree(l)}` : '']
    } else if (d.genre === 'ssh_fin') vue.titre = `Fin de la connexion SSH de ${d.objet}`
    else if (d.genre === 'ssh_ratee') {
      vue.titre = pluriel(Number(d.nombre), 'connexion SSH ratée', 'connexions SSH ratées')
      vue.faits = [`depuis ${pluriel(Number(d.adresses), 'adresse')}`]
      vue.note = 'Courant sur un serveur ouvert à Internet : ces tentatives n’ont pas abouti.'
    } else if (d.genre === 'sudo') {
      vue.titre = d.programme ? `${d.objet} a lancé ${d.programme.split('/').at(-1)}` : `Commande sudo refusée à ${d.objet}`
      vue.faits = [d.vers ? `en tant que ${d.vers}` : '']
    } else if (d.genre === 'commande') {
      vue.titre = l.message
      vue.faits = [`par ${d.objet}`, d.vers ? `en tant que ${d.vers}` : '', d.dossier ? `dans ${d.dossier}` : '']
    } else if (d.genre === 'commandes_en_plus') vue.titre = `${pluriel(Number(d.nombre), 'autre commande', 'autres commandes')} en une minute, sans le détail`
    else {
      vue.faits = [d.objet ?? '']
      if (l.level === 'WARN') vue.note = 'Normal après une mise à jour ou un réglage du serveur. Sinon, à vérifier.'
    }
  } else if (l.target === 'connexion') {
    vue.titre = `${majuscule(l.message)}${compte && ` : ${compte}`}`
    vue.faits = [traduits.erreur ?? '', provenance(l), d.client ? `sur ${d.client}` : '']
  } else if (l.target === 'action') {
    vue.titre = `${majuscule(ACTIONS[l.message] ?? l.message)}${d.cible ? ` : ${d.cible}` : ''}`
    vue.faits = [compte && `par ${compte}`]
  } else if (l.target === 'consultation') vue.faits = [compte && `par ${compte}`]
  else if (l.target === 'panique') {
    vue.titre = 'Plantage du service'
    vue.faits = [l.message]
  }

  if (l.seen) {
    const { before, since } = l.seen
    vue.etat = before ? { ton: 'ok', nom: 'Adresse connue' } : { ton: 'attention', nom: 'Nouvelle adresse' }
    vue.note = before ? `${pluriel(before, 'connexion')} avant celle-ci depuis cette adresse, la première le ${quand(since)}.` : `Première connexion gardée depuis cette adresse. ${l.target === 'vps' ? 'Si ce n’est pas toi, change le mot de passe et retire la clé.' : 'Si elle t’étonne, vérifie avec la personne.'}`
  }
  vue.faits = vue.faits.filter(Boolean)
  const suivie = ['vps', 'connexion', 'action', 'consultation'].includes(l.target)
  vue.champs = ([
    ['Fin', l.ended_at ? quand(l.ended_at) : d.genre === 'ssh' && d.session ? 'pas encore enregistrée' : ''],
    ...Object.entries(traduits).filter(([k]) => !suivie || !LUS.includes(k)).map(([k, v]) => [NOMS_CHAMPS[k] ?? k, v]),
    ['Durée', l.target !== 'requete' && l.duration_ms !== null ? millisecondes(l.duration_ms) : ''], ['Route', l.route], ['Navigateur', l.agent],
    ['Origine', suivie || l.target === 'requete' ? '' : l.target],
    ['Message', suivie || l.target === 'requete' || l.target === 'panique' ? '' : l.message],
  ] as [string, string | null | undefined][]).filter((c): c is [string, string] => !!c[1])
  return vue
}
