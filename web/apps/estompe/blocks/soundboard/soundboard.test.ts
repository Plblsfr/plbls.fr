import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { api } from '../../lib/api'
import { prefs } from '../../../../socle/lib/prefs.svelte'
import { voice } from '../vocal/voice.svelte'
import { soundboard } from './soundboard.svelte'

const lances: { play: ReturnType<typeof vi.fn>; pause: ReturnType<typeof vi.fn> }[] = []

beforeEach(() => {
  lances.length = 0
  vi.stubGlobal('Audio', class {
    volume = 1
    play = vi.fn(async () => {})
    pause = vi.fn()
    constructor(public src: string) { lances.push(this) }
  })
  voice.channelId = 'salon'
  voice.state = 'connected'
})

afterEach(() => {
  soundboard.couper(false)
  voice.channelId = null
  voice.state = 'idle'
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

it('coupe le son en cours et les suivants, puis les rétablit', async () => {
  vi.spyOn(api, 'soundBlobUrl').mockResolvedValue('blob:klaxon')
  const joue = () => soundboard.onPlayed({ channel_id: 'salon', sound_id: 'klaxon' })
  await joue()
  expect(lances[0].play).toHaveBeenCalledOnce()

  soundboard.couper(true)
  expect(prefs.soundboardsCoupes).toBe(true)
  expect(lances[0].pause).toHaveBeenCalledOnce()
  await joue()
  expect(lances).toHaveLength(1)

  soundboard.couper(false)
  await joue()
  expect(lances[1].play).toHaveBeenCalledOnce()
})

it('ne joue pas un son coupé pendant son chargement', async () => {
  let charge = (_: string) => {}
  vi.spyOn(api, 'soundBlobUrl').mockReturnValue(new Promise((r) => { charge = r }))
  const lecture = soundboard.onPlayed({ channel_id: 'salon', sound_id: 'lent' })
  soundboard.couper(true)
  charge('blob:lent')
  await lecture
  expect(lances.every((a) => !a.play.mock.calls.length)).toBe(true)
})
