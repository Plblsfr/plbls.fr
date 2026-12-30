import { confirmer, saisir } from '@plbls/ui-svelte'
import { ApiError } from '../../lib/api'
import { Lecture } from '$socle/lib/lecture.svelte'
import { notify } from '$socle/lib/ui'
import { sentinelleApi, type Banni } from './api'
import { privee } from './phrases'

export const bannis = new Lecture(() => sentinelleApi.bannis(), 'Impossible de lire les adresses bannies pour le moment.')

const debut = (ip: string) => {
  const [avant, apres] = ip.replace(/\/64$/, '').split('::')
  const a = avant.split(':').filter(Boolean)
  const b = (apres ?? '').split(':').filter(Boolean)
  return [...a, ...Array<string>(Math.max(0, 8 - a.length - b.length)).fill('0'), ...b].slice(0, 4).map((x) => Number.parseInt(x, 16)).join(':')
}
const memes = (a: string, b: string) => a === b || (a.includes(':') && b.includes(':') && debut(a) === debut(b))
export const bannie = (ip: string) => bannis.data?.bans.find((b) => memes(b.ip, ip) && !b.removing)
export const peutBannir = (ip: string | null): ip is string => !!ip && !!bannis.data && !privee(ip) && !bannie(ip)

export async function bannir(ip: string, raison = '') {
  const poser = async (force: boolean) => {
    bannis.data = await sentinelleApi.bannir(ip, raison, force)
    const b = bannie(ip)
    if (b?.applied) notify.ok(`${ip} est bannie`)
    else notify.info(`${ip} sera bannie dès que Cloudflare répondra`)
  }
  if (!(await confirmer({ titre: `Bannir ${ip} ?`, message: 'Cette adresse ne pourra plus ouvrir tes sites, ni joindre le VPS d’ici une minute. Elle peut être partagée par plusieurs personnes. Tu pourras la débannir dans Sécurité.', action: 'Bannir', destructif: true }))) return
  try {
    await poser(false)
  } catch (e) {
    if (!(e instanceof ApiError) || e.code !== 'admin_address') return notify.error(e, 'L’adresse n’a pas pu être bannie')
    if (!(await confirmer({ titre: 'C’est peut-être ton adresse', message: `Un administrateur s’est déjà connecté depuis ${ip}. Si c’est la tienne, tu ne pourras plus ouvrir tes sites ni joindre le VPS en SSH depuis cette connexion.`, action: 'Bannir quand même', destructif: true }))) return
    await poser(true).catch((x) => notify.error(x, 'L’adresse n’a pas pu être bannie'))
  }
}

export async function bannirAutre() {
  const ip = await saisir({ titre: 'Bannir une adresse', action: 'Continuer', saisie: { label: 'Adresse IP', requis: 'Écris une adresse IP.' } })
  if (ip?.trim()) await bannir(ip.trim())
}

export async function debannir(b: Banni) {
  try {
    await sentinelleApi.debannir(b.ip)
    notify.ok(`${b.ip} n’est plus bannie`)
  } catch (e) {
    notify.error(e, 'L’adresse n’a pas pu être débannie')
  }
  await bannis.lire()
}
