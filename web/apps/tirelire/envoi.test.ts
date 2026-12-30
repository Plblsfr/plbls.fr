import { describe, expect, it } from 'vitest'
import { bilan, lots, parGravite, raisonControle, type Issue } from './envoi'
import { releve } from './essais'

const fichier = (nom: string, taille: number) => new File([new Uint8Array(taille)], nom, { type: 'application/pdf' })

const MAX = { file_bytes: 8 << 20, upload_bytes: 32 << 20, files: 24 }

describe('envoi des relevés', () => {
  it('découpe en lots de 24 fichiers et 31 Mo au plus, écarte ce qui dépasse 8 Mo', () => {
    const petits = Array.from({ length: 30 }, (_, i) => fichier(`r${i}.pdf`, 10))
    const plan = lots([...petits, fichier('gros.pdf', 9 * 1024 * 1024)], MAX)
    expect(plan.lots.map((l) => l.length)).toEqual([24, 6])
    expect(plan.tropGros.map((f) => f.name)).toEqual(['gros.pdf'])
    const lourds = Array.from({ length: 5 }, (_, i) => fichier(`l${i}.pdf`, 7 * 1024 * 1024))
    expect(lots(lourds, MAX).lots.map((l) => l.length)).toEqual([4, 1])
  })

  it('fait le bilan et met les refus en tête', () => {
    const issues: Issue[] = [
      { file: 'a.pdf', status: 'imported', statement: releve(1, { operations: 41 }) },
      { file: 'b.pdf', status: 'already_imported', statement: releve(2) },
      { file: 'c.pdf', status: 'rejected', error: { code: 'checks_failed', message: '', gaps: [{ check: 'total_debits', expected: 1, read: 2 }], unrecognized_lines: [{ page: 2, text: 'x' }] } },
    ]
    expect(bilan(issues)).toEqual({ importes: 1, deja: 1, refuses: 1, operations: 41 })
    expect(parGravite(issues).map((i) => i.file)).toEqual(['c.pdf', 'a.pdf', 'b.pdf'])
    expect(raisonControle({ code: 'checks_failed', message: '', gaps: [{ check: 'total_debits', expected: 1, read: 2 }], unrecognized_lines: [{ page: 2, text: 'x' }] }))
      .toBe('les totaux lus ne correspondent pas aux totaux imprimés sur le relevé et une ligne du relevé n’a pas été reconnue.')
  })
})
