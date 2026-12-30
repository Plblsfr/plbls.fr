import type { IconName } from '@plbls/ui-svelte'
import { ongletsService } from './ongletsservice'
import { platform } from '../../../socle/lib/platform'
import { hrefs, type Route } from '../../../socle/lib/route.svelte'
import { servicesNav } from './servicesnav'
import { serviceInscrit } from '../../../socle/registre'

export interface Lieu { href: string; label: string; detail: string; icone: IconName; mots: string; reglage: boolean }

const MOTS: Record<string, string> = {
  [hrefs.admin('stats')]: 'chiffres configuration versions',
  [hrefs.admin('bot')]: 'message à tout le monde bot annonce',
  [hrefs.admin('logs')]: 'logs erreurs actions',
}

export function lieux(): Lieu[] {
  const ici: Route = { name: 'home' }
  return servicesNav(ici).filter((s) => s.id !== 'estompe' && !s.externe).flatMap((s): Lieu[] => {
    const espace = platform.spaces.find((e) => s.id === `space-${e.id}`)
    const pages = espace
      ? (espace.pages?.() ?? []).map((p) => ({ href: hrefs.space(espace.id, p.section), label: p.label, mots: p.mots ?? '', reglage: !!p.reglage }))
      : (ongletsService(serviceInscrit(s.id) ? { name: 'service', service: s.id } : ({ name: s.id } as Route))?.liens ?? []).map((l) => ({ href: l.href, label: l.label, mots: MOTS[l.href] ?? serviceInscrit(s.id)?.motsDesPages?.[l.href] ?? '', reglage: !!serviceInscrit(s.id)?.reglages?.includes(l.href) }))
    const accueil = pages.find((p) => p.href === s.href)
    return [
      { href: s.href, label: s.label, detail: 'Service', icone: s.icon, mots: [s.mots, accueil?.label, accueil?.mots, MOTS[s.href]].filter(Boolean).join(' '), reglage: false },
      ...pages.filter((p) => p !== accueil).map((p) => ({ ...p, detail: s.label, icone: s.icon })),
    ]
  })
}
