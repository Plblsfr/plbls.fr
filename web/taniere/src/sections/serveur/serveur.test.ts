import { expect, test } from 'vitest'
import { bilanDe, frequenceDe } from './serveur'

const passage = (status: string, message: string | null) => bilanDe({ id: '1', status, message, started_at: '' })

test('un passage du ménage se dit en français', () => {
  expect(passage('success', 'Manual Docker cleanup job executed successfully. Disk usage before: 62%, Disk usage after: 48%.')).toBe('Disque rempli à 62 % avant, 48 % après')
  expect(passage('success', 'No cleanup needed for this server')).toBe('Terminé')
  expect(passage('failed', null)).toBe('Raté : raison inconnue')
  expect(passage('running', null)).toBe('En cours')
})

test('une fréquence écrite en cron retrouve son nom, une autre reste telle quelle', () => {
  expect([frequenceDe('0 0 * * *'), frequenceDe('weekly'), frequenceDe('5 4 * * *')]).toEqual(['daily', 'weekly', '5 4 * * *'])
})
