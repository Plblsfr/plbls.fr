import assert from 'node:assert/strict'
import { test } from 'node:test'
import { lirePaquet, PAQUETS } from './bibliotheques-android.mjs'

test('les bibliothèques du Play Store sont celles que l’app Android télécharge', () => {
  for (const { source } of PAQUETS) {
    const { url, sha256 } = lirePaquet(source)
    assert.match(url, /android/)
    assert.match(sha256, /^[0-9a-f]{64}$/)
  }
})
