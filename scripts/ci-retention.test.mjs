import { test } from 'node:test'
import assert from 'node:assert/strict'
import { perimes, trierImages } from './ci-retention.mjs'

test('dépôt : trois versions par composant par numéro, rien pour un projet retiré, les autres tags intacts', () => {
  const tags = ['aegis-v1.9.0', 'aegis-v1.10.0', 'aegis-v1.2.0', 'aegis-v1.8.5', 'estompe-app-v1.0.0', 'quai-v0.1.0', 'ffmpeg-autobuild-2026-12-09-12-43']
  assert.deepEqual(perimes(tags, []), { releases: [], tags: ['aegis-v1.2.0', 'quai-v0.1.0'] })
})

test('dépôt : trois releases de livraison, le tag d’une release supprimée part avec elle', () => {
  const release = (tag_name, published_at, draft = false) => ({ tag_name, published_at, draft })
  const releases = [
    release('livraison-2027.01.02', '2027-01-02T10:00:00Z'), release('livraison-2027.01.02-2', '2027-01-02T12:00:00Z'),
    release('livraison-2027.01.01', '2027-01-01T10:00:00Z'), release('livraison-2027.01.03', '2027-01-03T10:00:00Z'),
    release('ffmpeg-autobuild-2026-12-09-12-43', '2026-12-09T10:00:00Z'), release('livraison-2027.01.04', null, true),
  ]
  const { releases: vieilles, tags } = perimes(releases.map((r) => r.tag_name).filter((t) => t !== 'livraison-2027.01.04'), releases)
  assert.deepEqual(vieilles.map((r) => r.tag_name), ['livraison-2027.01.01'])
  assert.deepEqual(tags, ['livraison-2027.01.01'])
})

test('images : trois versions, N-2 dépréciée, latest, cache et candidats récents gardés', () => {
  const maintenant = Date.parse('2027-01-31T00:00:00Z')
  const image = (id, created_at, ...tags) => ({ id, created_at, metadata: { container: { tags } } })
  const { depreciee, supprimer } = trierImages([
    image(1, '2027-01-30T00:00:00Z', '1.10.0', 'latest'), image(2, '2027-01-20T00:00:00Z', '1.9.0', 'candidat-b'), image(3, '2027-01-10T00:00:00Z', '1.8.0'),
    image(4, '2027-01-05T00:00:00Z', '1.7.0', 'deprecated'), image(5, '2027-01-01T00:00:00Z', 'buildcache'), image(6, '2027-01-29T00:00:00Z', 'candidat-c'),
    image(7, '2026-12-01T00:00:00Z', 'candidat-a'), image(8, '2026-12-01T00:00:00Z'),
  ], maintenant)
  assert.equal(depreciee, '1.8.0')
  assert.deepEqual(supprimer.map((e) => e.id), [4, 7])
})

test('images : moins de trois versions, aucune dépréciée', () => {
  assert.deepEqual(trierImages([{ id: 1, created_at: '2027-01-01T00:00:00Z', metadata: { container: { tags: ['1.0.0'] } } }]), { depreciee: undefined, supprimer: [] })
})
