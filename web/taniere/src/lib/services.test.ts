import { expect, test } from 'vitest'
import { etatDe, logo } from './services'

test('un état de Coolify donne un nom, une couleur et dit si le service est arrêté', () => {
  expect(['running:healthy', 'running:unhealthy', 'restarting:unknown', 'exited', 'degraded:unhealthy', 'paused'].map((s) => { const e = etatDe(s); return [e.nom, e.ton, e.arrete] })).toEqual([
    ['En marche', 'ok', false], ['En mauvaise santé', 'danger', false], ['Démarre', 'attention', false], ['Arrêté', 'danger', true], ['En partie arrêté', 'danger', false], ['paused', 'attention', false],
  ])
})

test('un nom affiché, avec ou sans accent, retrouve le logo de son service', () => {
  expect(['Régie', 'Stats', 'Voyages', 'estompe-api', 'Autre'].map(logo)).toEqual(['regie', 'stats', 'voyages', 'estompe', 'boite'])
})
