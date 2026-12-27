import { expect, it, vi } from 'vitest'
import { platform } from './platform'

const appels = vi.hoisted(() => [] as string[])
vi.mock('@tauri-apps/api/core', () => ({ invoke: async (cmd: string, args: unknown) => { appels.push(cmd === 'telechargement_destination' ? JSON.stringify(args) : cmd); return cmd === 'telechargement_destination' ? { id: '1', chemin: '/x' } : undefined } }))
vi.mock('@tauri-apps/plugin-updater', () => ({ check: async () => ({ version: '9.9.9', body: '', rawJson: {}, downloadAndInstall: async () => { appels.push('installer') } }) }))

it('relance l’app après une mise à jour, que macOS ne relance pas lui-même', async () => {
  await platform.updates.fetchRemote()
  expect(await platform.updates.install(null, () => {})).toBe(false)
  expect(appels.splice(0)).toEqual(['installer', 'relancer'])
})

it('enregistre dans Téléchargements sans ouvrir la fenêtre de choix, propre à Windows', async () => {
  const fin = await platform.enregistrement!.enregistrer({ url: 'https://exemple.fr/a', nom: 'a.txt', taille: 1 }, { demander: true, dossier: 'C:\\x', progression() {}, signal: new AbortController().signal }).catch((e) => e)
  expect(JSON.parse(appels[0])).toEqual({ nom: 'a.txt', demander: false, dossier: null })
  expect(fin).toBeDefined()
})
