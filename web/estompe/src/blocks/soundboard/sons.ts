export const SON_TAILLE_MAX = 1 << 20
export const SONS_PAR_SERVEUR = 30
export const FORMATS_SON = ['audio/mpeg', 'audio/mp3', 'audio/ogg', 'audio/wav', 'audio/wave', 'audio/x-wav']

export interface Joue { channel_id: string }
export interface EtatVocal { channelId: string | null; connecte: boolean; sourd: boolean }

export const doitJouer = (d: Joue, v: EtatVocal) => v.connecte && !v.sourd && v.channelId === d.channel_id

export const nomValide = (nom: string) => nom.length > 0 && [...nom].length <= 32 && nom.trim() === nom && !/\p{Cc}/u.test(nom)

export const nomPropose = (fichier: string) => [...fichier.replace(/\.[^.]*$/, '').replace(/[_-]+/g, ' ').trim()].slice(0, 32).join('').trim()

export const SON_DUREE_MAX_MS = 10_000
export const FREQUENCE_SON = 24_000

export interface Prise { echantillons: Float32Array; frequence: number; debut: number; fin: number }

export function encoderWav(echantillons: Float32Array, frequence: number): Blob {
  const donnees = echantillons.length * 2
  const vue = new DataView(new ArrayBuffer(44 + donnees))
  const texte = (pos: number, s: string) => { for (let i = 0; i < s.length; i++) vue.setUint8(pos + i, s.charCodeAt(i)) }
  texte(0, 'RIFF')
  vue.setUint32(4, 36 + donnees, true)
  texte(8, 'WAVE')
  texte(12, 'fmt ')
  vue.setUint32(16, 16, true)
  vue.setUint16(20, 1, true)
  vue.setUint16(22, 1, true)
  vue.setUint32(24, frequence, true)
  vue.setUint32(28, frequence * 2, true)
  vue.setUint16(32, 2, true)
  vue.setUint16(34, 16, true)
  texte(36, 'data')
  vue.setUint32(40, donnees, true)
  echantillons.forEach((v, i) => {
    const c = Math.max(-1, Math.min(1, v))
    vue.setInt16(44 + i * 2, Math.round(c < 0 ? c * 0x8000 : c * 0x7fff), true)
  })
  return new Blob([vue.buffer], { type: 'audio/wav' })
}

export function bornesSilence(echantillons: Float32Array, frequence: number, seuil = 0.02, marge = 0.05): { debut: number; fin: number } {
  let premier = echantillons.findIndex((v) => Math.abs(v) >= seuil)
  if (premier < 0) return { debut: 0, fin: echantillons.length }
  let dernier = echantillons.length - 1
  while (dernier > premier && Math.abs(echantillons[dernier]) < seuil) dernier--
  const m = Math.round(marge * frequence)
  premier = Math.max(0, premier - m)
  return { debut: premier, fin: Math.min(echantillons.length, dernier + 1 + m) }
}

export function normaliser(echantillons: Float32Array, crete = 0.9, gainMax = 8): Float32Array {
  let max = 0
  for (const v of echantillons) max = Math.max(max, Math.abs(v))
  if (!max) return echantillons
  const gain = Math.min(gainMax, crete / max)
  return echantillons.map((v) => v * gain)
}

export function prise(echantillons: Float32Array, frequence = FREQUENCE_SON): Prise {
  const max = Math.round((SON_DUREE_MAX_MS / 1000) * frequence)
  const e = normaliser(echantillons.subarray(0, max))
  return { echantillons: e, frequence, ...bornesSilence(e, frequence) }
}

export const extrait = (p: Prise) => encoderWav(p.echantillons.subarray(p.debut, Math.max(p.debut + 1, p.fin)), p.frequence)

export async function decoderMono(blob: Blob, frequence = FREQUENCE_SON): Promise<Float32Array> {
  const ctx = new AudioContext()
  const tampon = await ctx.decodeAudioData(await blob.arrayBuffer()).finally(() => void ctx.close())
  const rendu = new OfflineAudioContext(1, Math.max(1, Math.ceil(tampon.duration * frequence)), frequence)
  const source = rendu.createBufferSource()
  source.buffer = tampon
  source.connect(rendu.destination)
  source.start()
  return (await rendu.startRendering()).getChannelData(0).slice()
}
