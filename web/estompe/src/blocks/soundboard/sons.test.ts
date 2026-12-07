import { describe, expect, it } from 'vitest'
import { doitJouer, nomPropose, nomValide } from './sons'

describe('doitJouer', () => {
  const v = { channelId: 'a', connecte: true, sourd: false }
  it('joue dans le salon rejoint', () => {
    expect(doitJouer({ channel_id: 'a' }, v)).toBe(true)
  })
  it('ignore un autre salon, une connexion en cours ou le son coupé', () => {
    expect(doitJouer({ channel_id: 'b' }, v)).toBe(false)
    expect(doitJouer({ channel_id: 'a' }, { ...v, connecte: false })).toBe(false)
    expect(doitJouer({ channel_id: 'a' }, { ...v, sourd: true })).toBe(false)
    expect(doitJouer({ channel_id: 'a' }, { ...v, channelId: null })).toBe(false)
  })
})

describe('nomValide', () => {
  it('accepte 1 à 32 caractères sans espace autour', () => {
    expect(nomValide('Klaxon 📯')).toBe(true)
    expect(nomValide('a'.repeat(32))).toBe(true)
  })
  it('refuse le vide, les espaces autour, plus de 32 caractères et les caractères de contrôle', () => {
    expect(nomValide('')).toBe(false)
    expect(nomValide(' a')).toBe(false)
    expect(nomValide('a'.repeat(33))).toBe(false)
    expect(nomValide('a\nb')).toBe(false)
  })
})

describe('nomPropose', () => {
  it('reprend le nom du fichier sans extension', () => {
    expect(nomPropose('air_horn-fort.mp3')).toBe('air horn fort')
    expect(nomPropose(`${'x'.repeat(40)}.ogg`)).toBe('x'.repeat(32))
    expect(nomPropose('.mp3')).toBe('')
  })
})
