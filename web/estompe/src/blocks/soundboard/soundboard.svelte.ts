import { api } from '../../lib/api'
import { prefs } from '../../lib/prefs.svelte'
import { messageOf, notify } from '../../lib/ui'
import type { SoundboardSound } from '../../lib/types'
import { voice } from '../vocal/voice.svelte'
import { doitJouer, type Joue } from './sons'

class Soundboard {
  list = $state<SoundboardSound[]>([])
  lue = $state(false)
  erreur = $state('')
  private urls = new Map<string, Promise<string>>()

  async load() {
    try {
      this.list = await api.sounds()
      this.lue = true
      this.erreur = ''
    } catch (e) {
      this.erreur = messageOf(e, 'Impossible de lire les sons pour le moment.')
    }
  }

  duServeur(serverId: string) {
    return this.list.filter((s) => s.server_id === serverId)
  }

  async jouer(channelId: string, id: string) {
    try {
      await api.playSound(channelId, id)
    } catch (e) {
      notify.error(e)
    }
  }

  url(id: string) {
    let u = this.urls.get(id)
    if (!u) {
      u = api.soundBlobUrl(id)
      u.catch(() => this.urls.delete(id))
      this.urls.set(id, u)
    }
    return u
  }

  async onPlayed(d: Joue & { sound_id: string }) {
    if (!doitJouer(d, { channelId: voice.channelId, connecte: voice.state === 'connected', sourd: voice.deafened })) return
    const audio = new Audio(await this.url(d.sound_id).catch(() => ''))
    if (!audio.src) return
    audio.volume = 0.6
    if (prefs.speakerId && 'setSinkId' in audio) await (audio as HTMLAudioElement & { setSinkId(id: string): Promise<void> }).setSinkId(prefs.speakerId).catch(() => {})
    await audio.play().catch(() => {})
  }
}

export const soundboard = new Soundboard()
