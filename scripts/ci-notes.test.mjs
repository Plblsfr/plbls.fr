import { test } from 'node:test'
import assert from 'node:assert/strict'
import { notes } from './ci-notes.mjs'

test('les notes gardent ce qui change, sans les réserves internes, puis les versions et leurs images', () => {
  const section = '## api 1.1.0 / applis 1.2.0 - 2026-02-01\n\n### Nouveautés\n\n- [x] Catalogue. Tous les films, note 7.5 incluse. Non fait : la durée. Non vérifié : téléphone.\n\n### Corrections\n\n- [x] Virage : la vitesse est centrée. Non vérifié : voiture.\n'
  assert.equal(notes(section, [{ nom: 'estompe-api', version: '1.1.0', images: ['estompe', 'estompe-dictee'], depreciee: '0.9.0' }, { nom: 'virage', version: '0.7.0', images: [] }]),
    `## Nouveautés

- **Catalogue.** Tous les films, note 7.5 incluse.

## Corrections

- **Virage : la vitesse est centrée.**

## Versions livrées

| Composant | Version | Image | Dépréciée |
|---|---|---|---|
| estompe-api | 1.1.0 | \`ghcr.io/plblsfr/estompe:1.1.0\`<br>\`ghcr.io/plblsfr/estompe-dictee:1.1.0\` | 0.9.0 |
| virage | 0.7.0 |  |  |
`)
})

test('une livraison sans entrée le dit', () => {
  assert.equal(notes('', []), 'Aucun changement visible.\n')
})
