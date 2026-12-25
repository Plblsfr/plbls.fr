import type { PersonneProposee } from '@plbls/ui-svelte'
import { api } from './api'
import { hrefs } from './route.svelte'
import { shownName } from './roles'
import { app } from './store.svelte'
import type { ConvKey, Member, PermKey } from './types'

export interface Destinataire extends PersonneProposee { personne?: string; compte?: string; serveur?: string }

export const personnesProposees = (exclus: string[] = []): Destinataire[] => app.gens
  .filter((p) => !exclus.includes(p.id))
  .map((p) => ({ cle: p.id, personne: p.id, compte: p.sub, nom: p.nom, pseudo: p.pseudo, detail: p.ecrit ? 'Message privé' : p.serveur, groupe: 'Personnes' }))

export function salonsProposes(perms: PermKey[] = ['send_messages']): Destinataire[] {
  return app.servers.flatMap((s) => (app.details[s.id]?.channels ?? [])
    .filter((c) => c.kind === 'text' && !c.locked && perms.every((p) => app.can(s.id, p, c.id)))
    .map((c) => ({ cle: `c:${c.id}`, nom: `# ${c.name}`, detail: s.name, mots: s.name, groupe: 'Salons', serveur: s.id })))
}

export const membresProposes = (serverId: string, garder: (m: Member) => boolean = () => true): Destinataire[] => (app.details[serverId]?.members ?? [])
  .filter(garder)
  .map((m) => ({ cle: m.id, personne: m.id, nom: shownName(m), pseudo: m.pseudo, serveur: serverId }))
  .sort((a, b) => a.nom.localeCompare(b.nom, 'fr', { sensitivity: 'base' }))

export async function conversationAvec(d: Destinataire): Promise<{ key: ConvKey; href: string }> {
  if (!d.personne) return { key: d.cle, href: hrefs.channel(d.serveur!, d.cle.slice(2)) }
  const dm = await app.ouvrirDm(d.personne)
  return { key: `d:${dm.id}`, href: hrefs.dm(dm.id) }
}

export async function envoyerA(d: Destinataire, contenu: string): Promise<string> {
  const { key, href } = await conversationAvec(d)
  await (key.startsWith('d:') ? api.sendDMMessage(key.slice(2), contenu) : api.sendChannelMessage(key.slice(2), contenu))
  return href
}
