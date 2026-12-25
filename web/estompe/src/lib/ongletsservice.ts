import type { IconName } from '@plbls/ui-svelte'
import { hrefs, type Route } from './route.svelte'
import { app } from './store.svelte'
import { adminSection, titreSection } from './admin'
import { aTraiter } from './atraiter.svelte'
import { films } from '../sections/entracte/films.svelte'
import { rubriqueActive, rubriques } from '../sections/entracte/entracte'
import { sablier } from '../sections/sablier/sablier.svelte'
import { lienSablierActif, liensSablier } from '../sections/sablier/sablier'
import { LIENS_REGIE } from '../sections/regie/regie'
import { ONGLETS, ongletActif, vueDe } from '../sections/tirelire/vues'
import { LIENS as LIENS_PELLICULE, lienActif as lienPelliculeActif, vueDe as vuePellicule } from '../sections/pellicule/vues'
import { LIENS as LIENS_GRIFFON, lienActif as lienGriffonActif, vueDe as vueGriffon } from '../sections/griffon/vues'

export type LienService = { href: string; label: string; actif: boolean; compte?: number; alerte?: boolean; nouveau?: string; groupe?: string }
export type OngletsService = { titre: string; icon: IconName; liens: LienService[] }

export function ongletsService(r: Route): OngletsService | undefined {
  if (r.name === 'films') {
    return { titre: 'Entracte', icon: 'entracte', liens: rubriques(app.entracteMe?.permissions, films).map((l) => ({ href: hrefs.films(l.id), label: l.label, actif: rubriqueActive(l.id, r.section), compte: l.count, alerte: l.alerte })) }
  }
  if (r.name === 'stats') {
    const liens = liensSablier(sablier.nonVus, !!app.sablierMe?.permissions.admin)
    return { titre: 'Stats', icon: 'stats', liens: liens.map((l) => ({ href: hrefs.stats(l.id), label: l.label, actif: lienSablierActif(l.id, r.section, liens), nouveau: l.nouveau })) }
  }
  if (r.name === 'tirelire') {
    const actif = ongletActif(vueDe(r.section, r.id))
    return { titre: 'Tirelire', icon: 'comptes', liens: ONGLETS.map((o) => ({ href: o.href, label: o.label, actif: actif === o.id })) }
  }
  if (r.name === 'griffon') {
    const actif = lienGriffonActif(vueGriffon(r.section, r.id))
    return { titre: 'Griffon', icon: 'notes', liens: LIENS_GRIFFON.map((l) => ({ href: l.href, label: l.label, actif: actif === l.id })) }
  }
  if (r.name === 'pellicule') {
    const actif = lienPelliculeActif(vuePellicule(r.section, r.id))
    return { titre: 'Pellicule', icon: 'pellicule', liens: LIENS_PELLICULE.map((l) => ({ href: l.href, label: l.label, actif: actif === l.id })) }
  }
  if (r.name === 'voyages') {
    return { titre: 'Voyages', icon: 'voyages', liens: [{ href: hrefs.voyages(), label: 'Voyages', actif: r.section !== 'vehicules' }, { href: hrefs.voyages('vehicules'), label: 'Véhicules', actif: r.section === 'vehicules' }] }
  }
  if (r.name === 'regie') {
    return { titre: 'Régie', icon: 'regie', liens: LIENS_REGIE.map((l) => ({ href: hrefs.regie(l.id), label: l.label, actif: r.section === l.id })) }
  }
  if (r.name === 'admin') {
    const ici = adminSection(r.section, app.adminSections, aTraiter.lignes.length > 0)
    const liens = app.adminSections.map((s): LienService => ({ href: hrefs.admin(s.id), label: titreSection(s.label), actif: ici === s.id, groupe: s.groupe }))
    return { titre: 'Administration', icon: 'administration', liens: [...liens, ...ailleurs()] }
  }
  return undefined
}

const ailleurs = (): LienService[] => [
  ...(app.movies && app.entracteMe?.permissions.admin ? [{ href: hrefs.films('admin'), label: 'Demandes de films' }] : []),
  ...(app.regie ? [{ href: hrefs.regie(), label: 'Régie' }] : []),
  ...(app.sablierMe?.permissions.admin ? [{ href: hrefs.stats('admin'), label: 'Réglages de Stats' }] : []),
].map((l) => ({ ...l, actif: false, groupe: 'Ailleurs' }))
