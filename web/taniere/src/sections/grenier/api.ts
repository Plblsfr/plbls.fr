import { requestAt } from '../../lib/api'
import type { NasHistorique, NasPeriode, NasReleve } from './nas'

const URL = '/api/grenier'

export const grenierApi = {
  derniere: () => requestAt<NasReleve>(URL, 'GET', '/latest'),
  historique: (periode: NasPeriode) => requestAt<NasHistorique>(URL, 'GET', `/history?period=${periode}`),
}
