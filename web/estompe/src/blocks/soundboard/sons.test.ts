import { describe, expect, it } from 'vitest'
import { FREQUENCE_SON, SON_DUREE_MAX_MS, SON_TAILLE_MAX, bornesSilence, doitJouer, encoderWav, extrait, nomPropose, nomValide, normaliser, prise } from './sons'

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

describe('enregistrement au micro', () => {
  it('encode un WAV PCM 16 bits mono', async () => {
    const wav = encoderWav(new Float32Array([0, 1, -1, 2]), 24000)
    expect(wav.type).toBe('audio/wav')
    const v = new DataView(await wav.arrayBuffer())
    const texte = (p: number) => String.fromCharCode(...[0, 1, 2, 3].map((i) => v.getUint8(p + i)))
    expect([texte(0), texte(8), texte(12), texte(36)]).toEqual(['RIFF', 'WAVE', 'fmt ', 'data'])
    expect(v.getUint32(4, true)).toBe(36 + 8)
    expect([v.getUint16(20, true), v.getUint16(22, true), v.getUint32(24, true), v.getUint16(34, true)]).toEqual([1, 1, 24000, 16])
    expect(v.getUint32(40, true)).toBe(8)
    expect([0, 1, 2, 3].map((i) => v.getInt16(44 + i * 2, true))).toEqual([0, 32767, -32768, 32767])
  })

  it('retire le silence au début et à la fin, avec une marge', () => {
    const e = new Float32Array(1000)
    e[300] = 0.5
    e[600] = -0.5
    expect(bornesSilence(e, 1000, 0.02, 0.05)).toEqual({ debut: 250, fin: 651 })
    expect(bornesSilence(e, 1000, 0.02, 1)).toEqual({ debut: 0, fin: 1000 })
    expect(bornesSilence(new Float32Array(10), 1000)).toEqual({ debut: 0, fin: 10 })
  })

  it('normalise la crête sans dépasser le gain maximal', () => {
    expect([...normaliser(new Float32Array([0.5, -0.25]), 0.9)]).toEqual([expect.closeTo(0.9), expect.closeTo(-0.45)])
    expect([...normaliser(new Float32Array([0.01]), 0.9, 8)]).toEqual([expect.closeTo(0.08)])
    expect([...normaliser(new Float32Array([0, 0]))]).toEqual([0, 0])
  })

  it('limite une prise à la durée maximale et tient sous la taille permise', () => {
    const e = new Float32Array(FREQUENCE_SON * 15).fill(0.3)
    const p = prise(e)
    expect(p.echantillons.length).toBe((FREQUENCE_SON * SON_DUREE_MAX_MS) / 1000)
    expect(p.debut).toBe(0)
    expect(p.fin).toBe(p.echantillons.length)
    expect(extrait(p).size).toBeLessThanOrEqual(SON_TAILLE_MAX)
    expect(extrait({ ...p, debut: 10, fin: 5 }).size).toBe(46)
  })
})
