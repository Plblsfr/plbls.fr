import { expect, it, vi } from 'vitest'

const ordre: string[] = []
const liberer: (() => void)[] = []
const options: unknown[] = []
let jeton = true
vi.mock('../../lib/api', async (orig) => ({
  ...(await orig<typeof import('../../lib/api')>()),
  usesBearer: () => jeton,
  fichierAt: (_b: string, chemin: string, _d: string, o?: unknown) => { ordre.push(chemin); options.push(o); return new Promise((r) => liberer.push(() => r({ blob: new Blob(), nom: '' }))) },
}))
URL.createObjectURL = () => 'blob:x'
const { pelliculeApi, source } = await import('./api')

it('fait passer les images urgentes de la visionneuse avant les miniatures en attente', async () => {
  for (let k = 0; k < 8; k++) void source(`g${k}`, 'thumbnail')
  const apercu = source('v', 'preview', true)
  await Promise.resolve()
  expect(ordre).toHaveLength(6)
  liberer.shift()!()
  await vi.waitFor(() => expect(ordre).toHaveLength(7))
  expect(ordre[6]).toBe('/media/v/preview')
  liberer.forEach((l) => l())
  await expect(apercu).resolves.toBe('blob:x')
})

it('relit les octets hors du cache sur le web, où la visionneuse a pu y laisser une réponse sans CORS', () => {
  options.length = 0
  void pelliculeApi.octets('v', 'preview')
  jeton = false
  void pelliculeApi.octets('v', 'preview')
  expect(options).toEqual([undefined, { cache: 'reload' }])
})
