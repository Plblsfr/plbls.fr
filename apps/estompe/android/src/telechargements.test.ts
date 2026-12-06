import { describe, expect, it } from 'vitest'
import { telechargerAndroid } from './telechargements'

describe('téléchargement d’un fichier sur Android', () => {
  it('confie le lien et le nom au gestionnaire de téléchargements', async () => {
    const appels: [string, string][] = []
    const t = telechargerAndroid(() => ({ telechargerFichier: (u, n) => { appels.push([u, n]); return '' } }))
    expect(await t('https://films.example/download/j', 'Film (2020).mkv')).toBeNull()
    expect(appels).toEqual([['https://films.example/download/j', 'Film (2020).mkv']])
  })

  it('rend le refus de l’app (permission, lien invalide)', async () => {
    const t = telechargerAndroid(() => ({ telechargerFichier: () => 'Autorise l’accès au stockage, puis relance le téléchargement.' }))
    expect(await t('https://films.example/download/j', 'Film.mkv')).toBe('Autorise l’accès au stockage, puis relance le téléchargement.')
  })

  it('demande une mise à jour quand l’app est trop ancienne', async () => {
    expect(await telechargerAndroid(() => undefined)('https://films.example/download/j', 'Film.mkv')).toMatch(/mets-la à jour/)
  })
})
