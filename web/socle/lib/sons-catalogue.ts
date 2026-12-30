export const EVENEMENTS_SONS = [
  { id: 'micCoupe', label: 'Micro coupé', groupe: 'moi' },
  { id: 'micActive', label: 'Micro réactivé', groupe: 'moi' },
  { id: 'casqueCoupe', label: 'Casque coupé', groupe: 'moi' },
  { id: 'casqueActive', label: 'Casque réactivé', groupe: 'moi' },
  { id: 'pttAppui', label: 'Touche de parole enfoncée', groupe: 'moi' },
  { id: 'pttRelache', label: 'Touche de parole relâchée', groupe: 'moi' },
  { id: 'arrivee', label: 'Je rejoins un salon', groupe: 'salon' },
  { id: 'depart', label: 'Je quitte le salon', groupe: 'salon' },
  { id: 'autreArrive', label: "Quelqu'un arrive", groupe: 'salon' },
  { id: 'autrePart', label: "Quelqu'un part", groupe: 'salon' },
  { id: 'partage', label: "Un partage d'écran commence", groupe: 'salon' },
  { id: 'connexionPerdue', label: 'Connexion perdue', groupe: 'salon' },
  { id: 'message', label: 'Message ou mention reçus', groupe: 'messages' },
] as const

export type SonVocal = (typeof EVENEMENTS_SONS)[number]['id']
export type ChoixSon = 'feutre' | 'classique' | 'perso' | 'aucun'
export type Famille = 'feutre' | 'classique'

export const FAMILLES: { id: Famille; label: string }[] = [
  { id: 'feutre', label: 'Feutré' },
  { id: 'classique', label: 'Classique' },
]

export const SONS_DEFAUT: Record<SonVocal, ChoixSon> = {
  micCoupe: 'feutre', micActive: 'feutre', casqueCoupe: 'feutre', casqueActive: 'feutre', pttAppui: 'aucun', pttRelache: 'aucun',
  arrivee: 'feutre', depart: 'feutre', autreArrive: 'feutre', autrePart: 'feutre', partage: 'feutre', connexionPerdue: 'feutre', message: 'feutre',
}

export const SONS_DES_AUTRES: readonly SonVocal[] = ['autreArrive', 'autrePart', 'partage']

export const CHOIX_SONS: readonly ChoixSon[] = ['feutre', 'classique', 'perso', 'aucun']

export const MAX_SON_PERSO = 150 << 10

export function migrerAnciensSons(p: Record<string, unknown>): { sons: Partial<Record<SonVocal, ChoixSon>>; sonsPerso: Partial<Record<SonVocal, string>> } {
  const sons: Partial<Record<SonVocal, ChoixSon>> = {}
  const sonsPerso: Partial<Record<SonVocal, string>> = {}
  const ancien = (choix: unknown, fichier: unknown, cibles: SonVocal[]) => {
    for (const s of cibles) {
      if (choix === 'off') sons[s] = 'aucun'
      else if (choix === 'custom' && typeof fichier === 'string' && fichier) { sons[s] = 'perso'; sonsPerso[s] = fichier }
    }
  }
  ancien(p.joinSound, p.customJoin, ['arrivee', 'autreArrive'])
  ancien(p.leaveSound, p.customLeave, ['depart', 'autrePart'])
  return { sons, sonsPerso }
}

export function lireSons(v: unknown): Partial<Record<SonVocal, ChoixSon>> {
  if (!v || typeof v !== 'object') return {}
  return Object.fromEntries(Object.entries(v).filter(([k, c]) => k in SONS_DEFAUT && CHOIX_SONS.includes(c as ChoixSon))) as Partial<Record<SonVocal, ChoixSon>>
}

export function lireSonsPerso(v: unknown): Partial<Record<SonVocal, string>> {
  if (!v || typeof v !== 'object') return {}
  return Object.fromEntries(Object.entries(v).filter(([k, s]) => k in SONS_DEFAUT && typeof s === 'string' && s.startsWith('data:audio/'))) as Partial<Record<SonVocal, string>>
}
