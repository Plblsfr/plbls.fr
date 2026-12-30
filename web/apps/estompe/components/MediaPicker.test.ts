import { render } from '@testing-library/svelte'
import { afterEach, expect, it, vi } from 'vitest'
import { platform as web } from '@platform'
import { setPlatform, type CaptureDriver } from '../../../socle/lib/platform'
import { voice } from '../blocks/vocal/voice.svelte'
import MediaPicker from './MediaPicker.svelte'

const refus = async () => { throw new Error('capture refusée') }
const ouvrir = async (capture: Partial<CaptureDriver>) => {
  setPlatform({ ...web, capture: { listSources: refus, thumbUrl: async () => '', ...capture } })
  await voice.pickScreen()
  return { choix: vi.spyOn(voice, 'pickScreen').mockResolvedValue(), vue: render(MediaPicker) }
}
afterEach(() => { vi.restoreAllMocks(); voice.closePicker(); setPlatform(web) })

it('ouvre la fenêtre du système quand la liste est refusée et que la plateforme a ce repli', async () => {
  const { choix } = await ouvrir({ repli: true })
  await vi.waitFor(() => expect(choix).toHaveBeenCalledWith('system'))
  expect(voice.picker).toBeNull()
})

it('garde la liste et le dit sans ce repli', async () => {
  const { choix, vue } = await ouvrir({})
  expect(await vue.findByRole('alert')).toHaveTextContent('Impossible de lister')
  expect(choix).not.toHaveBeenCalled()
})

it("ne propose le son que si l'app l'envoie", async () => {
  const { vue } = await ouvrir({ listSources: async () => [], sansSon: true })
  await voice.chooseSource({ id: 'e', kind: 'screen', title: 'Écran', app: '', width: 1920, height: 1080 })
  expect(await vue.findByText(/sans le son/)).toBeInTheDocument()
  expect(vue.queryByText(/Partager le son/)).toBeNull()
})
