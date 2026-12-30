import type { IconName } from '@plbls/ui-svelte'
import { hrefs, type Route } from '../../../socle/lib/route.svelte'
import { app } from '../../../apps/estompe/lib/store.svelte'
import { ADMIN_SECTIONS, adminSection } from '../../../apps/estompe/lib/admin'
import { serviceInscrit, type LienService } from '../../../socle/registre'

export type OngletsService = { titre: string; icon: IconName; liens: LienService[] }

export function ongletsService(r: Route): OngletsService | undefined {
  if (r.name === 'service') {
    const s = serviceInscrit(r.service)
    return s && { titre: s.nom, icon: s.icone, liens: s.onglets(r.section, r.id) }
  }
  if (r.name === 'admin') {
    const ici = adminSection(r.section).id
    return { titre: 'Administration', icon: 'cle', liens: ADMIN_SECTIONS.map((s) => ({ href: hrefs.admin(s.id), label: s.label, actif: ici === s.id, groupe: s.groupe })) }
  }
  return undefined
}
