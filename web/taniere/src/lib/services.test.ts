import { expect, test } from 'vitest'
import { etatDe } from './services'

test('un état de Coolify donne un nom, une couleur et dit si le service est arrêté', () => {
  expect(['running:healthy', 'running:unhealthy', 'restarting:unknown', 'exited', 'degraded:unhealthy', 'paused'].map((s) => { const e = etatDe(s); return [e.nom, e.ton, e.arrete] })).toEqual([
    ['En marche', 'ok', false], ['En mauvaise santé', 'danger', false], ['Démarre', 'attention', false], ['Arrêté', 'danger', true], ['En partie arrêté', 'danger', false], ['paused', 'attention', false],
  ])
})
