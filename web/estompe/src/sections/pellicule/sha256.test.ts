import { describe, expect, it } from 'vitest'
import { Sha256, empreinte } from './sha256'

const hex = (s: string | Uint8Array) => new Sha256().ajouter(typeof s === 'string' ? new TextEncoder().encode(s) : s).hex()

describe('sha256', () => {
  it('donne les empreintes de référence', () => {
    expect(hex('')).toBe('e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855')
    expect(hex('abc')).toBe('ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad')
    expect(hex('abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq')).toBe('248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1')
  })

  it('donne la même empreinte quel que soit le découpage, comme crypto.subtle', async () => {
    const o = new Uint8Array(200_003).map((_, i) => (i * 31 + 7) & 255)
    const attendu = Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', o)), (b) => b.toString(16).padStart(2, '0')).join('')
    expect(hex(o)).toBe(attendu)
    const h = new Sha256()
    for (let p = 0; p < o.length; p += 1000 + (p % 77)) h.ajouter(o.subarray(p, p + 1000 + (p % 77)))
    expect(h.hex()).toBe(attendu)
    const lus: number[] = []
    expect(await empreinte(new Blob([o]), (n) => lus.push(n), 65_536)).toBe(attendu)
    expect(lus.at(-1)).toBe(o.length)
  })
})
