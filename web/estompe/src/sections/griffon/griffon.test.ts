import { describe, expect, it, type Mock, vi } from 'vitest'
import { ApiError } from '../../lib/api'
import type { ClientGriffon, Dossier, Note, Synchro } from './api'
import { depotMemoire } from './depot'
import { chercherLocalement, EtatGriffon, refusAvantEnvoi } from './griffon.svelte'

const T = '2026-12-01T10:00:00Z'

const note = (id: string, x: Partial<Note> = {}): Note => ({
  id, folder_id: null, title: id, content: '', tags: [], links: [], version: 1, revision: 1, updated_by: 'sub-a', created_at: T, updated_at: T, deleted_at: null, role: 'owner', ...x,
})
const dossier = (id: string, x: Partial<Dossier> = {}): Dossier => ({ id, parent_id: null, name: id, revision: 1, created_at: T, updated_at: T, deleted_at: null, role: 'owner', ...x })
const synchro = (notes: Note[], folders: Dossier[] = [], cursor = 10, visible?: Synchro['visible']): Synchro => ({
  cursor, notes, folders, visible: visible ?? { notes: notes.map((n) => n.id), folders: folders.map((d) => d.id) },
})

const horsLigne = () => new ApiError(0, 'timeout', 'Le serveur ne répond pas.')

let courant: EtatGriffon | null = null

function client(c: Partial<Record<keyof ClientGriffon, unknown>> = {}) {
  return {
    me: vi.fn(), synchroniser: vi.fn(async () => synchro([], [], 1, { notes: Object.keys(courant?.notes ?? {}), folders: Object.keys(courant?.dossiers ?? {}) })),
    creerNote: vi.fn(async (n: { id: string; title: string; content: string; folder_id: string | null }) => note(n.id, { ...n, version: 1 })),
    ecrireNote: vi.fn(async (id: string, e: { title: string; content: string; folder_id: string | null; version: number }) => note(id, { title: e.title, content: e.content, folder_id: e.folder_id, version: e.version + 1 })),
    supprimerNote: vi.fn(async () => undefined), restaurerNote: vi.fn(async (id: string) => note(id)),
    creerDossier: vi.fn(async (d: { id: string; name: string; parent_id: string | null }) => dossier(d.id, d)),
    modifierDossier: vi.fn(async (id: string, m: Partial<Dossier>) => dossier(id, m)), supprimerDossier: vi.fn(async () => undefined),
    restaurerDossier: vi.fn(async (id: string) => dossier(id)), viderCorbeille: vi.fn(async () => undefined), chercher: vi.fn(async () => ({ results: [] })),
    partages: vi.fn(async () => ({ given: [], received: [] })), partager: vi.fn(), retirerPartage: vi.fn(), joindre: vi.fn(), fichier: vi.fn(), ...c,
  } as unknown as Record<keyof ClientGriffon, Mock>
}

function monter(api = client(), depot = depotMemoire()) {
  const minuteurs: (() => void)[] = []
  const etat = new EtatGriffon(api as unknown as ClientGriffon, { depot: () => depot, appareil: () => 'Test', minuteur: (f) => { minuteurs.push(f); return minuteurs.length }, annuler: () => {} })
  courant = etat
  return { etat, api, depot }
}

describe('état de Griffon', () => {
  it('charge le cache local puis synchronise depuis son curseur', async () => {
    const depot = depotMemoire({ curseur: 5, notes: [note('a')], dossiers: [], file: [] })
    const api = client({ synchroniser: vi.fn(async () => synchro([note('b')], [], 12, { notes: ['a', 'b'], folders: [] })) })
    const { etat } = monter(api, depot)
    await etat.ouvrir('sub-a')
    expect(api.synchroniser).toHaveBeenCalledWith(5)
    expect(Object.keys(etat.notes).sort()).toEqual(['a', 'b'])
    expect(etat.curseur).toBe(12)
    expect(etat.reseau).toBe('en-ligne')
  })

  it('oublie ce qui n’est plus visible et resynchronise tout si un élément inconnu apparaît', async () => {
    const depot = depotMemoire({ curseur: 5, notes: [note('a'), note('perdue')], dossiers: [], file: [] })
    const sync = vi.fn(async (depuis: number) => (depuis === 0 ? synchro([note('a'), note('partagee', { role: 'read' })], [], 20) : synchro([], [], 5, { notes: ['a', 'partagee'], folders: [] })))
    const { etat } = monter(client({ synchroniser: sync }), depot)
    await etat.ouvrir('sub-a')
    expect(sync.mock.calls.map((c) => c[0])).toEqual([5, 0])
    expect(Object.keys(etat.notes).sort()).toEqual(['a', 'partagee'])
    expect(etat.partagesRecus.notes.map((n) => n.id)).toEqual(['partagee'])
  })

  it('n’envoie une note neuve qu’à partir du premier mot, et l’oublie si on la quitte vide', async () => {
    const { etat, api, depot } = monter()
    await etat.ouvrir('sub-a')
    const vide = etat.creerNote(null)
    await etat.synchroniser()
    await etat.sauvegarderMaintenant()
    expect(etat.notes[vide]).toBeDefined()
    expect(depot.etat?.notes).toEqual([])
    const ecrite = etat.creerNote(null)
    expect(etat.notes[vide]).toBeUndefined()
    etat.modifierNote(ecrite, { title: 'Liste' })
    etat.modifierNote(ecrite, { title: 'Liste de courses' })
    etat.quitterVide(ecrite)
    await etat.envoyer()
    expect(api.creerNote.mock.calls.map((c) => c[0])).toEqual([{ id: ecrite, folder_id: null, title: 'Liste de courses', content: '' }])
    expect(api.supprimerNote).not.toHaveBeenCalled()
    const quittee = etat.creerNote(null)
    etat.quitterVide(quittee)
    expect(Object.keys(etat.notes)).toEqual([ecrite])
  })

  it('crée la note neuve avant d’y joindre un fichier', async () => {
    const { etat, api } = monter(client({ joindre: vi.fn(async () => ({ id: 'f1' })) }))
    await etat.ouvrir('sub-a')
    const id = etat.creerNote(null)
    await etat.joindre(id, new Blob(['x'], { type: 'image/png' }), 'x.png')
    await etat.envoyer()
    expect(api.creerNote.mock.invocationCallOrder[0]).toBeLessThan(api.joindre.mock.invocationCallOrder[0])
  })

  it('crée et écrit hors ligne, puis envoie au retour du réseau sans fausse alerte de conflit', async () => {
    let enLigne = false
    const api = client({ synchroniser: vi.fn(async () => { if (!enLigne) throw horsLigne(); return synchro([]) }) })
    api.creerNote.mockImplementation(async (n: Note) => { if (!enLigne) throw horsLigne(); return note(n.id, { ...n, version: 1 }) })
    const { etat, depot } = monter(api)
    await etat.ouvrir('sub-a')
    expect(etat.reseau).toBe('hors-ligne')
    const id = etat.creerNote(null, 'Idée', 'premier jet')
    await etat.envoyer()
    etat.modifierNote(id, { content: 'deuxième jet #idée' })
    expect(etat.file).toHaveLength(1)
    expect(etat.notes[id].tags).toEqual(['idée'])
    await etat.sauvegarderMaintenant()
    expect(depot.etat?.file).toHaveLength(1)
    enLigne = true
    api.synchroniser.mockImplementation(async () => synchro([note(id, { content: 'deuxième jet #idée', tags: ['idée'] })]))
    await etat.synchroniser()
    expect(api.creerNote).toHaveBeenLastCalledWith({ id, folder_id: null, title: 'Idée', content: 'deuxième jet #idée' })
    expect(etat.file).toEqual([])
    etat.modifierNote(id, { content: 'troisième' })
    await etat.envoyer()
    expect(api.ecrireNote).toHaveBeenLastCalledWith(id, expect.objectContaining({ version: 1, content: 'troisième', device: 'Test' }))
    expect(etat.notes[id].version).toBe(2)
  })

  it('une écriture envoyée pendant une autre repart de la version renvoyée', async () => {
    let finir: (n: Note) => void = () => {}
    const api = client()
    api.ecrireNote.mockImplementationOnce(() => new Promise<Note>((r) => { finir = r }))
    const { etat } = monter(api, depotMemoire({ curseur: 1, notes: [note('a', { version: 3 })], dossiers: [], file: [] }))
    await etat.ouvrir('sub-a')
    etat.modifierNote('a', { content: 'x' })
    const envoi = etat.envoyer()
    await Promise.resolve()
    etat.modifierNote('a', { content: 'xy' })
    finir(note('a', { content: 'x', version: 4 }))
    await envoi
    await etat.envoyer()
    expect(api.ecrireNote.mock.calls.map((c) => [c[1].content, c[1].version])).toEqual([['x', 3], ['xy', 4]])
    expect(etat.notes.a).toMatchObject({ content: 'xy', version: 5 })
  })

  it('un conflit garde les deux versions et poursuit les modifications dans la copie', async () => {
    const api = client()
    const copie = note('copie', { title: 'a (conflit Test, 2026-12-02 10:00)', content: 'mien', version: 1 })
    api.ecrireNote.mockImplementationOnce(async () => { throw new ApiError(409, 'conflict', 'conflit', { note: note('a', { content: 'serveur', version: 5 }), copy: copie }) })
    const { etat } = monter(api, depotMemoire({ curseur: 1, notes: [note('a', { version: 3 })], dossiers: [], file: [] }))
    await etat.ouvrir('sub-a')
    etat.modifierNote('a', { content: 'mien' })
    await etat.envoyer()
    expect(etat.notes.a.content).toBe('serveur')
    expect(etat.notes.copie.content).toBe('mien')
    expect(etat.conflits).toEqual([{ de: 'a', vers: 'copie', titre: copie.title }])
    expect(etat.file).toEqual([])
    expect(etat.erreur).toBe('')
  })

  it('un refus garde le texte, même après rechargement, jusqu’à ce qu’on le mette dans une nouvelle note', async () => {
    const api = client()
    api.ecrireNote.mockImplementationOnce(async () => { throw new ApiError(403, 'read_only', 'lecture seule') })
    const { etat, depot } = monter(api, depotMemoire({ curseur: 1, notes: [note('a')], dossiers: [], file: [] }))
    await etat.ouvrir('sub-a')
    etat.modifierNote('a', { content: 'mon texte' })
    await etat.envoyer()
    expect(etat.file).toEqual([])
    expect(etat.refus.a.raison).toBe('tu ne peux plus modifier cette note.')
    await etat.sauvegarderMaintenant()
    const relu = monter(client({ synchroniser: vi.fn(async () => synchro([note('a', { content: 'serveur', role: 'read', version: 2 })])) }), depot).etat
    await relu.ouvrir('sub-a')
    expect(relu.notes.a).toMatchObject({ content: 'mon texte', role: 'read' })
    const copie = relu.garderMonTexte('a')
    expect(relu.refus).toEqual({})
    expect(relu.notes[copie]).toMatchObject({ content: 'mon texte', role: 'owner' })
    await vi.waitFor(() => expect(relu.notes.a?.content).toBe('serveur'))
  })

  it('réunit les changements de deux personnes sur des lignes différentes, sans copie', async () => {
    const api = client()
    const leur = note('a', { content: '- [x] Pain\n- [ ] Lait\n- [ ] Couches', version: 4 })
    api.ecrireNote.mockImplementationOnce(async () => { throw new ApiError(409, 'conflict', 'conflit', { note: leur }) })
    const { etat } = monter(api, depotMemoire({ curseur: 1, notes: [note('a', { content: '- [ ] Pain\n- [ ] Lait', version: 3 })], dossiers: [], file: [] }))
    await etat.ouvrir('sub-a')
    etat.modifierNote('a', { content: '- [ ] Pain\n- [x] Lait' })
    await etat.envoyer()
    expect(api.ecrireNote.mock.calls[0][1]).toMatchObject({ merge: true, version: 3 })
    expect(api.ecrireNote.mock.calls[1][1]).toMatchObject({ content: '- [x] Pain\n- [x] Lait\n- [ ] Couches', version: 4 })
    expect(Object.keys(etat.notes)).toEqual(['a'])
    expect(etat.conflits).toEqual([])
  })

  it('ne crée une copie que si la même ligne a changé des deux côtés', async () => {
    const api = client()
    api.ecrireNote.mockImplementationOnce(async () => { throw new ApiError(409, 'conflict', 'conflit', { note: note('a', { content: 'Lait entier', version: 4 }) }) })
    const { etat } = monter(api, depotMemoire({ curseur: 1, notes: [note('a', { content: 'Lait', version: 3 })], dossiers: [], file: [] }))
    await etat.ouvrir('sub-a')
    etat.modifierNote('a', { content: 'Lait écrémé' })
    await etat.envoyer()
    const [conflit] = etat.conflits
    expect(conflit.ligne).toBe(true)
    expect(etat.notes.a.content).toBe('Lait entier')
    expect(etat.notes[conflit.vers]).toMatchObject({ content: 'Lait écrémé', title: expect.stringMatching(/^a \(ta version de \d\d:\d\d\)$/) })
    expect(api.creerNote).toHaveBeenCalledTimes(1)
  })

  it('n’écrit pas une note en lecture seule', async () => {
    const { etat } = monter(client(), depotMemoire({ curseur: 1, notes: [note('a', { role: 'read' })], dossiers: [], file: [] }))
    await etat.ouvrir('sub-a')
    etat.modifierNote('a', { content: 'x' })
    etat.supprimerNote('a')
    expect(etat.file).toEqual([])
  })

  it('dossiers : arbre, déplacement sans boucle, corbeille et restauration', async () => {
    const { etat } = monter()
    await etat.ouvrir('sub-a')
    const a = etat.creerDossier(null, 'A')
    const b = etat.creerDossier(a, 'B')
    const n = etat.creerNote(b, 'n')
    expect(etat.sousDossiers(null).map((d) => d.name)).toEqual(['A'])
    expect(etat.chemin(b).map((d) => d.name)).toEqual(['A', 'B'])
    expect(etat.deplacerDossier(a, b)).toBe(false)
    await etat.envoyer()
    etat.supprimerDossier(a)
    expect(etat.notes[n].deleted_at).not.toBeNull()
    expect(etat.corbeille.dossiers.map((d) => d.id)).toEqual([a])
    expect(etat.corbeille.notes).toEqual([])
    etat.restaurerDossier(a)
    expect(etat.notes[n].deleted_at).toBeNull()
    expect(etat.dossiers[b].deleted_at).toBeNull()
  })

  it('supprimer une note jamais envoyée ne laisse aucune trace', async () => {
    const api = client({ synchroniser: vi.fn(async () => { throw horsLigne() }) })
    const { etat } = monter(api)
    await etat.ouvrir('sub-a')
    const id = etat.creerNote(null, 'x')
    etat.supprimerNote(id)
    expect(etat.notes[id]).toBeUndefined()
    expect(etat.file).toEqual([])
  })

  it('tags, rétroliens et titre', async () => {
    const { etat } = monter(client(), depotMemoire({ curseur: 1, notes: [note('a', { title: 'Courses' }), note('b', { links: ['courses'], tags: ['maison'] }), note('c', { tags: ['maison', 'été'], deleted_at: T })], dossiers: [], file: [] }))
    await etat.ouvrir('sub-a')
    expect(etat.retroliens('a').map((n) => n.id)).toEqual(['b'])
    expect(etat.parTitre(' courses ')?.id).toBe('a')
    expect(etat.tags).toEqual([{ tag: 'maison', nombre: 1 }])
  })

  it('cherche localement hors ligne, sans accents', async () => {
    const api = client({ synchroniser: vi.fn(async () => { throw horsLigne() }) })
    const { etat } = monter(api, depotMemoire({ curseur: 1, notes: [note('a', { title: 'Recettes', content: 'Les crêpes au lait' }), note('b', { content: 'autre' })], dossiers: [], file: [] }))
    await etat.ouvrir('sub-a')
    const r = await etat.chercher('CREPES')
    expect(r.local).toBe(true)
    expect(r.resultats.map((x) => x.id)).toEqual(['a'])
    expect(r.resultats[0].snippet).toContain('\u{e000}crêpes\u{e001}')
    expect(api.chercher).not.toHaveBeenCalled()
  })

  it('remplace la référence locale d’une image envoyée', async () => {
    const api = client({ joindre: vi.fn(async () => ({ id: 'f1', note_id: 'a', name: 'x.png', type: 'image/png', size: 3, created_at: T })) })
    const { etat, depot } = monter(api, depotMemoire({ curseur: 1, notes: [note('a')], dossiers: [], file: [] }))
    await etat.ouvrir('sub-a')
    const src = await etat.joindre('a', new Blob(['png'], { type: 'image/png' }), 'x.png')
    etat.modifierNote('a', { content: `![x](${src})` })
    await etat.envoyer()
    await etat.envoyer()
    expect(etat.notes.a.content).toBe('![x](griffon:file/f1)')
    expect(depot.images.has('f1')).toBe(true)
    expect(api.ecrireNote).toHaveBeenLastCalledWith('a', expect.objectContaining({ content: '![x](griffon:file/f1)' }))
  })

  it('garde un fichier refusé dans la note, avec sa raison, puis le renvoie', async () => {
    let refuse = true
    const api = client({ joindre: vi.fn(async () => { if (refuse) throw new ApiError(403, 'read_only', 'lecture seule'); return { id: 'f1' } }) })
    const { etat, depot } = monter(api, depotMemoire({ curseur: 1, notes: [note('a')], dossiers: [], file: [] }))
    await etat.ouvrir('sub-a')
    const src = await etat.joindre('a', new Blob(['png'], { type: 'image/png' }), 'x.png')
    etat.modifierNote('a', { content: `![](${src})` })
    await etat.envoyer()
    await etat.sauvegarderMaintenant()
    expect(etat.notes.a.content).toBe(`![](${src})`)
    expect(depot.etat?.refusFichiers).toEqual({ [src]: { note: 'a', nom: 'x.png', type: 'image/png', raison: 'Tu ne peux plus modifier cette note.', reessayer: true } })
    refuse = false
    etat.reessayerFichier(src)
    expect(etat.refusFichiers).toEqual({})
    await etat.envoyer()
    await etat.envoyer()
    expect(etat.notes.a.content).toBe('![](griffon:file/f1)')
  })

  it('un fichier trop gros ne part pas et ne se renvoie pas', async () => {
    const { etat, api } = monter()
    await etat.ouvrir('sub-a')
    const id = etat.creerNote(null)
    const gros = new File([new Uint8Array(10 * 1024 * 1024 + 1)], 'gros.pdf', { type: 'application/pdf' })
    const src = await etat.joindre(id, gros, gros.name, refusAvantEnvoi(gros, 10 << 20))
    await etat.envoyer()
    expect(api.joindre).not.toHaveBeenCalled()
    expect(etat.refusFichiers[src]).toMatchObject({ nom: 'gros.pdf', raison: 'Il dépasse 10 Mo.', reessayer: false })
    await etat.retirerFichier(src)
    expect(etat.refusFichiers).toEqual({})
  })
})

describe('recherche locale', () => {
  it('exige tous les mots et respecte le tag', () => {
    const n = [note('a', { content: 'pain lait', tags: ['courses'] }), note('b', { content: 'pain' })]
    expect(chercherLocalement(n, 'pain lait').map((x) => x.id)).toEqual(['a'])
    expect(chercherLocalement(n, '', 'courses').map((x) => x.id)).toEqual(['a'])
  })
})
