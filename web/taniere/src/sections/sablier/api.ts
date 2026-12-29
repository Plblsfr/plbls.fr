import { appel, lectures, lire, MOT_EFFACER, type Catalogue, type Journal, type LecturesSablier, type Periode, type Personnes, type SaisieTrophee, type Totaux, type TropheeAdmin } from '$plbls/sections/sablier/sablier'

const enc = encodeURIComponent

export const lecturesDe = (sub: string): LecturesSablier => lectures(`/admin/people/${enc(sub)}`)

export const adminApi = {
  personnes: () => appel<Personnes>('GET', '/admin/people'),
  effacer: (sub: string) => appel<void>('DELETE', `/admin/people/${enc(sub)}/data`, { confirm: MOT_EFFACER }),
  totaux: (periode: Periode, date: string) => lire<Totaux>('/admin/totals', periode, date),
  journal: (avant?: number | null, limite = 50) => appel<Journal>('GET', `/admin/audit?limit=${limite}${avant ? `&before=${avant}` : ''}`),
  trophees: () => appel<TropheeAdmin[]>('GET', '/admin/trophies'),
  creer: (t: SaisieTrophee) => appel<TropheeAdmin>('POST', '/admin/trophies', t),
  modifier: (id: number, t: SaisieTrophee) => appel<TropheeAdmin>('PATCH', `/admin/trophies/${id}`, t),
  catalogue: () => appel<Catalogue>('GET', '/admin/catalogue'),
}
