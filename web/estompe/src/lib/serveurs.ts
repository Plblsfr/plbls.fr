import { confirmer } from '@plbls/ui-svelte'
import { api } from './api'
import { lienPublic } from './config'
import { hrefs, router } from './route.svelte'
import { app } from './store.svelte'

export const creerLienInvitation = async (id: string) => lienPublic(hrefs.join((await api.createServerInvite(id)).code))

export const lienOuvert = <T extends { max_uses?: number | null; expires_at?: string | null }>(liens: T[]): T | undefined => liens.find((l) => !l.max_uses && !l.expires_at)

export async function quitterServeur(id: string, nom: string): Promise<boolean> {
  if (!(await confirmer({ titre: 'Quitter le serveur', message: `Quitter « ${nom} » ? Pour y revenir, il te faudra une nouvelle invitation.`, action: 'Quitter le serveur', destructif: true }))) return false
  await api.leaveServer(id)
  const r = router.current
  if (r.name === 'channel' && r.serverId === id) router.go(hrefs.home())
  app.dropServer(id)
  return true
}
