import { confirmer } from '@plbls/ui-svelte'
import { api } from './api'
import { lienPublic } from './config'
import { hrefs, router } from './route.svelte'
import { app } from './store.svelte'

export const creerLienInvitation = async (id: string) => lienPublic(hrefs.join((await api.createServerInvite(id)).code))

export async function copier(texte: Promise<string>): Promise<boolean> {
  try {
    await navigator.clipboard.write([new ClipboardItem({ 'text/plain': texte.then((t) => new Blob([t], { type: 'text/plain' })) })])
    return true
  } catch {
    const t = await texte
    return navigator.clipboard.writeText(t).then(() => true, () => false)
  }
}

export async function quitterServeur(id: string, nom: string): Promise<boolean> {
  if (!(await confirmer({ titre: 'Quitter le serveur', message: `Quitter « ${nom} » ? Pour y revenir, il te faudra une nouvelle invitation.`, action: 'Quitter le serveur', destructif: true }))) return false
  await api.leaveServer(id)
  const r = router.current
  if (r.name === 'channel' && r.serverId === id) router.go(hrefs.home())
  app.dropServer(id)
  return true
}
