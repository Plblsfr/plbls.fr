import { prefs } from '../../../socle/lib/prefs.svelte'
import { CHOIX_SONS, SONS_DEFAUT, SONS_DES_AUTRES, type ChoixSon, type Famille, type SonVocal } from '../../../socle/lib/sons-catalogue'

type Motif = { notes: [demiTons: number, debut: number][]; octave?: number }

const MOTIFS: Record<SonVocal, Motif> = {
  micCoupe: { notes: [[7, 0], [0, 0.09]] },
  micActive: { notes: [[0, 0], [7, 0.09]] },
  casqueCoupe: { notes: [[7, 0], [3, 0.08], [-5, 0.16]], octave: -1 },
  casqueActive: { notes: [[-5, 0], [3, 0.08], [7, 0.16]], octave: -1 },
  pttAppui: { notes: [[12, 0]] },
  pttRelache: { notes: [[7, 0]] },
  arrivee: { notes: [[0, 0], [4, 0.08], [7, 0.16], [12, 0.24]] },
  depart: { notes: [[12, 0], [7, 0.08], [4, 0.16], [0, 0.24]] },
  autreArrive: { notes: [[5, 0], [12, 0.11]] },
  autrePart: { notes: [[12, 0], [5, 0.11]] },
  partage: { notes: [[0, 0], [12, 0.06], [19, 0.12]] },
  connexionPerdue: { notes: [[6, 0], [0, 0.14], [6, 0.28], [0, 0.42]], octave: -1 },
  message: { notes: [[5, 0], [12, 0.1]] },
}

const TIMBRES: Record<Famille, { base: number; etirement: number; duree: number; forme: OscillatorType; attaque: number; filtre: number; niveau: number }> = {
  feutre: { base: 330, etirement: 1.25, duree: 0.28, forme: 'triangle', attaque: 0.02, filtre: 900, niveau: 0.3 },
  classique: { base: 660, etirement: 1, duree: 0.1, forme: 'sine', attaque: 0.005, filtre: 0, niveau: 0.25 },
}

export function notesDuSon(son: SonVocal, famille: Famille): { frequence: number; debut: number }[] {
  const { notes, octave = 0 } = MOTIFS[son]
  const t = TIMBRES[famille]
  return notes.map(([demiTons, debut]) => ({ frequence: t.base * 2 ** (demiTons / 12 + octave), debut: debut * t.etirement }))
}

export function choixSon(son: SonVocal): ChoixSon {
  const c = prefs.sons[son]
  if (c === 'perso' && !prefs.sonsPerso[son]) return SONS_DEFAUT[son] === 'aucun' ? 'aucun' : 'feutre'
  return c && CHOIX_SONS.includes(c) ? c : SONS_DEFAUT[son]
}

let nePasDeranger = () => false
export const suivreNePasDeranger = (f: () => boolean) => { nePasDeranger = f }

export function doitJouer(son: SonVocal, { casque = false }: { casque?: boolean } = {}): boolean {
  if ((son !== 'message' && !prefs.voiceSounds) || choixSon(son) === 'aucun') return false
  if (prefs.sonsNePasDeranger && nePasDeranger()) return false
  if (SONS_DES_AUTRES.includes(son) && (casque || prefs.sonsMiensSeuls)) return false
  return true
}

let ctx: AudioContext | null = null
let perso: HTMLAudioElement | null = null

function synthetiser(son: SonVocal, famille: Famille, volume: number) {
  ctx ??= new AudioContext()
  const c = ctx
  if (c.state === 'suspended') void c.resume().catch(() => {})
  const t = TIMBRES[famille]
  const sortie = c.createGain()
  sortie.gain.value = volume
  if (t.filtre) {
    const f = c.createBiquadFilter()
    f.type = 'lowpass'
    f.frequency.value = t.filtre
    f.connect(c.destination)
    sortie.connect(f)
  } else sortie.connect(c.destination)
  const depart = c.currentTime + 0.01
  for (const { frequence, debut } of notesDuSon(son, famille)) {
    const o = c.createOscillator()
    const g = c.createGain()
    const t0 = depart + debut
    o.type = t.forme
    o.frequency.value = frequence
    g.gain.setValueAtTime(0.0001, t0)
    g.gain.exponentialRampToValueAtTime(t.niveau, t0 + t.attaque)
    g.gain.exponentialRampToValueAtTime(0.0001, t0 + t.attaque + t.duree)
    o.connect(g).connect(sortie)
    o.start(t0)
    o.stop(t0 + t.attaque + t.duree + 0.05)
  }
}

export function essayerSon(son: SonVocal, choix: ChoixSon = choixSon(son)) {
  if (choix === 'aucun') return
  const volume = Math.min(1, Math.max(0, prefs.soundVolume / 100))
  if (!volume) return
  try {
    if (choix === 'perso') {
      const src = prefs.sonsPerso[son]
      if (!src) return
      perso?.pause()
      perso = new Audio(src)
      perso.volume = volume
      void perso.play().catch(() => {})
      return
    }
    synthetiser(son, choix, volume)
  } catch { /* audio indisponible */ }
}

export function jouerSon(son: SonVocal, options?: { casque?: boolean }) {
  if (doitJouer(son, options)) essayerSon(son)
}
