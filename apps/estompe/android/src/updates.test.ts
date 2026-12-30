import { afterEach, expect, it, vi } from 'vitest'

const nativeFetch = vi.hoisted(() => vi.fn(async () => new Response('{"version":"9.9.9"}')))
vi.mock('../../crates/core/ts/tauri', () => ({ nativeFetch }))

import { updates } from './updates'

const pont = (playStore: boolean) => { (window as unknown as { EstompeNative?: unknown }).EstompeNative = { playStore: () => playStore } }
afterEach(() => { delete (window as unknown as { EstompeNative?: unknown }).EstompeNative; nativeFetch.mockClear() })

it('laisse le Play Store proposer ses mises à jour', async () => {
  pont(true)
  expect(await updates.fetchRemote()).toBeNull()
  expect(nativeFetch).not.toHaveBeenCalled()
})

it("propose l'APK publié hors du Play Store", async () => {
  pont(false)
  expect(await updates.fetchRemote()).toEqual({ version: '9.9.9' })
})
