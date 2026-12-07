export const SON_TAILLE_MAX = 1 << 20
export const SONS_PAR_SERVEUR = 30
export const FORMATS_SON = ['audio/mpeg', 'audio/mp3', 'audio/ogg', 'audio/wav', 'audio/wave', 'audio/x-wav']

export interface Joue { channel_id: string }
export interface EtatVocal { channelId: string | null; connecte: boolean; sourd: boolean }

export const doitJouer = (d: Joue, v: EtatVocal) => v.connecte && !v.sourd && v.channelId === d.channel_id

export const nomValide = (nom: string) => nom.length > 0 && [...nom].length <= 32 && nom.trim() === nom && !/\p{Cc}/u.test(nom)

export const nomPropose = (fichier: string) => [...fichier.replace(/\.[^.]*$/, '').replace(/[_-]+/g, ' ').trim()].slice(0, 32).join('').trim()
