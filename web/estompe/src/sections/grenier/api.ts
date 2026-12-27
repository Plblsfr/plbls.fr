import { requestAt } from '../../lib/api'
import { config } from '../../lib/config'
import type { NasHistorique, NasPeriode, NasReleve } from './nas'

const URL = config.grenierUrl
export const grenierOn = () => !!URL
export interface GrenierMe { sub: string; name: string; email: string; permissions: { admin: boolean } }

export const grenierApi = {
  me: () => requestAt<GrenierMe>(URL, 'GET', '/me', undefined, { discret: true }),
  derniere: () => requestAt<NasReleve>(URL, 'GET', '/latest'),
  historique: (periode: NasPeriode) => requestAt<NasHistorique>(URL, 'GET', `/history?period=${periode}`),
}
