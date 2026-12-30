import { describe, expect, it } from 'vitest'
import { bilan, cleDe, type Colonne, colonneVide, type Essai, ordres, saisieDe, type Table, valeur } from './postgres'

const l = { serveur: 's', base: 'b', schema: 'public', table: 'a"b' }
const colonne = (c: Partial<Colonne> = {}): Colonne => ({ name: 'prix', type: 'integer', required: false, default: null, computed: false, automatic: false, ...c })

describe('ordres SQL', () => {
  it('protège les noms et les valeurs', () => {
    expect(valeur("l'eau")).toBe("'l''eau'")
    expect(valeur("\\'; DROP")).toBe("E'\\\\''; DROP'")
    expect(valeur(null)).toBe('NULL')
    expect(ordres.supprimerLigne(l, { id: "1' OR 1=1" })).toBe(`DELETE FROM "public"."a""b" WHERE "id" = '1'' OR 1=1'`)
  })
  it('crée une table avec sa clé', () => {
    expect(ordres.creerTable('public', 'notes', [{ ...colonneVide(), nom: 'id', type: 'bigint', cle: true }, { ...colonneVide(), nom: ' titre ', obligatoire: true, defaut: "''" }]))
      .toBe(`CREATE TABLE "public"."notes" ("id" bigint, "titre" text DEFAULT '' NOT NULL, PRIMARY KEY ("id"))`)
  })
  it('ne change que ce qui diffère dans une colonne', () => {
    expect(ordres.modifierColonne(l, colonne(), saisieDe(colonne()))).toBe('')
    expect(ordres.modifierColonne(l, colonne({ default: '0' }), { ...saisieDe(colonne({ default: '0' })), nom: 'cout', type: 'text', obligatoire: true }))
      .toBe('ALTER TABLE "public"."a""b" ALTER COLUMN "prix" DROP DEFAULT, ALTER COLUMN "prix" TYPE text USING "prix"::text, ALTER COLUMN "prix" SET DEFAULT 0, ALTER COLUMN "prix" SET NOT NULL; ALTER TABLE "public"."a""b" RENAME COLUMN "prix" TO "cout"')
  })
  it('ajoute et modifie une ligne', () => {
    expect(ordres.ajouterLigne(l, {})).toBe('INSERT INTO "public"."a""b" DEFAULT VALUES')
    expect(ordres.ajouterLigne(l, { a: '1', b: null })).toBe(`INSERT INTO "public"."a""b" ("a", "b") VALUES ('1', NULL)`)
    expect(ordres.modifierLigne(l, { id: '3' }, { a: '' })).toBe(`UPDATE "public"."a""b" SET "a" = '' WHERE "id" = '3'`)
  })
  it('retrouve la clé d’une ligne', () => {
    const t = { columns: [colonne({ name: 'x' }), colonne({ name: 'id' })], key: ['id'] } as Table
    expect(cleDe(t, ['a', '7'])).toEqual({ id: '7' })
  })
})

describe('bilan', () => {
  it('ne dit bon que si toutes les bases sont revenues sans erreur', () => {
    const base = { name: 'a', state: 'ok' as const, tables: 2, rows: 5, live_tables: 2 }
    const e = (c: Partial<Essai>): Essai => ({ source: 's', copy_made_at: '', started_at: '', finished_at: '', step: 'menage', error: null, databases: [base], cleaned: true, ...c })
    expect(bilan(e({}))).toMatchObject({ ok: true, texte: '1 base, 2 tables, 5 lignes.' })
    expect(bilan(e({ databases: [] })).ok).toBe(false)
    expect(bilan(e({ error: 'ERROR:  x' })).ok).toBe(false)
    expect(bilan(e({ databases: [base, { ...base, name: 'b', state: 'missing' }] }))).toMatchObject({ ok: false, texte: 'b : absente de la copie' })
  })
})
