// Signalement de bugs (EST-105) : catégories, informations techniques et brouillon du formulaire.
import { debug, formatEntry } from '../../../socle/lib/debuglog.svelte'
import { app } from '../../../apps/estompe/lib/store.svelte'
import { nomDeRoute, router } from '../../../socle/lib/route.svelte'
import { voice } from '../../../apps/estompe/blocks/vocal/voice.svelte'
import { api } from '../../../apps/estompe/lib/api'
import { config } from '../../../socle/lib/config'
import { platform } from '../../../socle/lib/platform'
import { notify } from '../../../socle/lib/ui'
import type { ReportInput } from '../../../apps/estompe/lib/types'
import { REPORT_CATEGORIES, SUPPRESSION_COMPTE } from '../../../socle/lib/signalements'

export const CATEGORIES_BUG = REPORT_CATEGORIES.filter((c) => !['interface', SUPPRESSION_COMPTE].includes(c.id))

export const MAX_SHOTS = config.capturesMax
export const IMAGES = ['image/png', 'image/jpeg', 'image/gif', 'image/webp']
const MAX_LOG_LINES = 300
const DRAFT_KEY = 'estompe.report-draft'

/** Plateforme au vocabulaire du serveur (les apps d'ordinateur s'annoncent « windows », « macos » ou « linux » au temps réel). */
export const reportPlatform = () => { const p = platform.id(); return ['windows', 'macos', 'linux'].includes(p) ? 'desktop' : p }

const SERVICES: Record<string, string> = { films: 'entracte', stats: 'sablier', tirelire: 'tirelire', pellicule: 'pellicule', voyages: 'escale' }
export const reportService = () => SERVICES[nomDeRoute(router.current)] ?? 'estompe'

export async function signaler(r: ReportInput, images: Blob[]) {
  const { id } = await api.sendReport(r)
  let perdues = 0
  for (const i of images) await api.sendReportImage(id, i).catch(() => perdues++)
  if (perdues) notify.fail(`Ton message est bien parti, mais pas ${perdues > 1 ? `${perdues} images` : 'une image'}.`)
}

/** Dernières lignes du journal debug, déjà expurgées à l'écriture (voir `redact`). */
export const recentLogs = () => debug.entries.slice(-MAX_LOG_LINES).map(formatEntry).join('\n')

/** Informations ajoutées au signalement ; chaque ligne est décochable avant l'envoi. */
export function techInfo(): Record<string, string> {
  const r = router.current
  const server = r.name === 'channel' ? app.details[r.serverId] : undefined
  const channel = server?.channels.find((c) => c.id === (r.name === 'channel' ? r.channelId : ''))
  const where = r.name === 'channel' ? `serveur « ${server?.server.name ?? '?'} », salon « ${channel?.name ?? '?'} »` : r.name === 'dm' ? 'message privé' : nomDeRoute(r)
  const call = voice.channelId ? app.channel(voice.channelId) : null
  return {
    Plateforme: reportPlatform(),
    Version: __APP_VERSION__,
    Système: navigator.platform || 'inconnu',
    Navigateur: navigator.userAgent,
    Écran: where,
    Vocal: voice.state === 'idle' || !call ? 'inactif' : `${voice.state} dans « ${call.channel.name} »`,
  }
}

export interface Draft { title: string; description: string; category: string }
export function loadDraft(): Draft {
  try {
    const d = JSON.parse(localStorage.getItem(DRAFT_KEY) ?? '')
    if (typeof d.title === 'string' && typeof d.description === 'string') return { title: d.title, description: d.description, category: String(d.category ?? '') }
  } catch { /* pas de brouillon */ }
  return { title: '', description: '', category: '' }
}
export function saveDraft(d: Draft) {
  try { if (d.title || d.description) localStorage.setItem(DRAFT_KEY, JSON.stringify(d)); else localStorage.removeItem(DRAFT_KEY) } catch { /* stockage indisponible */ }
}
