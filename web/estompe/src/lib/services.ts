import { serviceInscrit } from '../socle/registre'

export type ServiceIntegre = 'movies' | 'stats' | 'tirelire' | 'griffon' | 'escale'
export type Service = ServiceIntegre | (string & {})

const NOMS: Record<ServiceIntegre, string> = {
  movies: 'Entracte', stats: 'Stats', tirelire: 'Tirelire', griffon: 'Griffon', escale: 'Voyages',
}
export const nomDuService = (s: Service): string => serviceInscrit(s)?.nom ?? NOMS[s as ServiceIntegre]

const CLE = 'estompe-services'
type Memoire = { sub: string; acces: Partial<Record<Service, boolean>> }

function lire(): Memoire {
  try {
    const m = JSON.parse(localStorage.getItem(CLE) ?? '')
    if (typeof m?.sub === 'string' && m.acces && typeof m.acces === 'object') return m
  } catch { return { sub: '', acces: {} } }
  return { sub: '', acces: {} }
}

export const accesConnu = (service: Service): boolean | undefined => lire().acces[service]
export const subConnu = () => lire().sub

export function retenirAcces(service: Service, sub: string, acces: boolean) {
  const m = lire()
  try { localStorage.setItem(CLE, JSON.stringify({ sub, acces: { ...(m.sub === sub ? m.acces : {}), [service]: acces } })) } catch { return }
}

export function oublierServices() {
  try { localStorage.removeItem(CLE) } catch { return }
}
