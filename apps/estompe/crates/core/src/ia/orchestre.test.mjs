import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { PassThrough } from 'node:stream'
import { test } from 'node:test'
import { HAIKU, Orchestre, ajouterUsage, cheminRelatif, editeurDev, idValide, lireControle, lireVerdict, relecteursPermis, servir } from './orchestre.mjs'

const roles = { dev: [{ modele: 'llama.cpp/qwen', editeur: 'Qwen' }], review: [{ modele: 'llama.cpp/qwen-relu', editeur: 'qwen' }, { modele: 'llama.cpp/gemma', editeur: 'Google' }], controle: [{ modele: 'llama.cpp/gemma', editeur: 'Google' }] }

test('règles : identifiants, chemins, éditeurs, verdicts', () => {
  assert.ok(idValide('t1-api'))
  assert.ok(!idValide('../x'))
  assert.ok(!idValide('T1'))
  assert.equal(cheminRelatif('../secret'), null)
  assert.equal(cheminRelatif('a/../../b'), null)
  assert.equal(cheminRelatif('C:/x'), null)
  assert.ok(cheminRelatif('src/a.ts'))
  const config = { roles }
  assert.equal(editeurDev(config, HAIKU), 'Anthropic')
  assert.equal(editeurDev(config, 'llama.cpp/gemma'), null)
  assert.deepEqual(relecteursPermis(config, 'Qwen').map((m) => m.modele), ['llama.cpp/gemma'])
  assert.equal(relecteursPermis(config, 'Anthropic').length, 2)
  assert.equal(lireVerdict('1. ok\nVERDICT: OK'), 'ok')
  assert.equal(lireVerdict('VERDICT: OK\n…\nverdict : a corriger'), 'a_corriger')
  assert.equal(lireVerdict('rien'), 'illisible')
  assert.deepEqual(lireControle('ECHEC: npm test : x\nECHEC: clippy : y'), { passe: false, echecs: ['npm test : x', 'clippy : y'] })
  assert.deepEqual(lireControle('tout va bien\nTOUT_PASSE'), { passe: true, echecs: [] })
  const u = ajouterUsage({}, { 'claude-haiku-5-5': { inputTokens: 2, outputTokens: 4, cacheReadInputTokens: 10, costUSD: 0.5 } })
  ajouterUsage(u, { 'claude-haiku-5-5': { inputTokens: 1, outputTokens: 1, costUSD: 0.25 } })
  assert.deepEqual(u, { 'claude-haiku-5-5': { entree: 3, sortie: 5, cache: 10, cout: 0.75, tours: 2 } })
})

const FAUX_PI = `
const fs = require('node:fs')
const args = process.argv.slice(2)
const regles = args[args.indexOf('--append-system-prompt') + 1]
const consigne = fs.readFileSync(args.find((a) => a.startsWith('@')).slice(1), 'utf8')
if (regles.startsWith('Tu es un développeur')) {
  fs.appendFileSync('a.txt', consigne.includes('corrections') ? 'corrigé\\n' : 'fait\\n')
  console.log('a.txt modifié')
} else if (regles.startsWith('Tu es relecteur')) {
  console.log(consigne.includes('corrigé') ? 'VERDICT: OK' : '1. il manque la correction\\nVERDICT: A_CORRIGER')
} else {
  fs.writeFileSync('salete.txt', 'x')
  console.log('ECHEC: npm test : a.test.js plante')
}
`

function depot() {
  const dossier = mkdtempSync(join(tmpdir(), 'orchestre-'))
  const projet = join(dossier, 'principal')
  execFileSync('git', ['init', '-q', '-b', 'atelier/s1', projet])
  for (const [k, v] of [['user.name', 'test'], ['user.email', 't@t'], ['commit.gpgsign', 'false']]) execFileSync('git', ['-C', projet, 'config', k, v])
  writeFileSync(join(projet, 'a.txt'), 'départ\n')
  execFileSync('git', ['-C', projet, 'add', '-A'])
  execFileSync('git', ['-C', projet, 'commit', '-q', '-m', 'départ'])
  const pi = join(dossier, 'faux-pi.cjs')
  writeFileSync(pi, FAUX_PI)
  return { projet, config: { node: process.execPath, pi, renforts: [], projet, dossierTaches: dossier, branche: 'atelier/s1', contexte: 32768, tours: 1, roles } }
}

test('cycle complet : dev, review, correction, limite de tours, contrôle, fin', async () => {
  const { projet, config } = depot()
  const o = new Orchestre(config)
  await assert.rejects(o.developper({ taches: [{ id: 't1', consigne: 'x', fichiers: [], modele: 'llama.cpp/gemma' }] }), /rôle dev/)
  await assert.rejects(o.developper({ taches: [{ id: 't1', consigne: 'x'.repeat(50000), fichiers: [], modele: 'llama.cpp/qwen' }] }), /trop grosse/)
  const dev = await o.developper({ taches: [{ id: 't1', consigne: 'ajoute une ligne', fichiers: ['a.txt'], modele: 'llama.cpp/qwen' }] })
  assert.match(dev, /a\.txt \| 1 \+/)
  assert.equal(o.etat.taches.t1.statut, 'a_relire')
  assert.deepEqual(o.etat.ordre, ['t1'])
  await assert.rejects(o.developper({ taches: [{ id: 't1', consigne: 'x', fichiers: [], modele: 'llama.cpp/qwen' }] }), /existe déjà/)
  await assert.rejects(o.relire({ taches: [{ id: 't1', modele: 'llama.cpp/qwen-relu' }] }), /ne peut pas relire du code de Qwen/)
  assert.match(await o.relire({ taches: [{ id: 't1', modele: 'llama.cpp/gemma' }] }), /Verdict : a_corriger/)
  assert.equal(o.etat.taches.t1.statut, 'a_corriger')
  await o.corriger({ taches: [{ id: 't1' }] })
  assert.match(await o.relire({ taches: [{ id: 't1', modele: 'llama.cpp/gemma' }] }), /Verdict : ok/)
  await assert.rejects(o.corriger({ taches: [{ id: 't1' }] }), /1 tours de correction déjà faits/)
  execFileSync('git', ['-C', projet, 'merge', '-q', '--no-ff', '-m', 'fusion', 'atelier/s1-t1'])
  assert.equal(readFileSync(join(projet, 'a.txt'), 'utf8').replace(/\r/g, ''), 'départ\nfait\ncorrigé\n')
  const controle = await o.controler({})
  assert.match(controle, /1 échec\(s\) :\n- npm test : a\.test\.js plante/)
  assert.equal(execFileSync('git', ['-C', projet, 'status', '--porcelain']).toString(), '')
  assert.match(await o.terminer(), /t1 : fusionnée, branche supprimée/)
  const etat = JSON.parse(readFileSync(join(config.dossierTaches, 'etat.json'), 'utf8'))
  assert.equal(etat.taches.t1.tours, 1)
  assert.equal(etat.taches.t1.statut, 'fusionnee')
  assert.equal(etat.activite, null)
  assert.deepEqual(etat.modeles['llama.cpp/qwen'].roles, ['dev'])
  assert.equal(etat.modeles['llama.cpp/qwen'].appels, 2)
  assert.deepEqual(etat.modeles['llama.cpp/gemma'].roles, ['review', 'controle'])
  assert.equal(etat.modeles['llama.cpp/gemma'].appels, 3)
  assert.deepEqual(etat.controles.map((c) => [c.passe, c.echecs]), [[false, ['npm test : a.test.js plante']]])
})

test('serveur MCP : initialisation, liste et erreur d’outil', async () => {
  const entree = new PassThrough()
  const recus = []
  const fin = servir(new Orchestre(depot().config), entree, (o) => recus.push(o))
  entree.write(`${JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'initialize', params: { protocolVersion: '2025-06-18' } })}\n`)
  entree.write(`${JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' })}\n`)
  entree.write(`${JSON.stringify({ jsonrpc: '2.0', id: 2, method: 'tools/list' })}\n`)
  entree.write(`${JSON.stringify({ jsonrpc: '2.0', id: 3, method: 'tools/call', params: { name: 'corriger', arguments: { taches: [{ id: 'zz' }] } } })}\n`)
  entree.end()
  await fin
  await new Promise((r) => setTimeout(r, 50))
  assert.equal(recus[0].result.protocolVersion, '2025-06-18')
  assert.deepEqual(recus[1].result.tools.map((t) => t.name), ['modeles', 'developper', 'relire', 'corriger', 'controler', 'terminer'])
  assert.equal(recus[2].result.isError, true)
  assert.match(recus[2].result.content[0].text, /tâche inconnue : zz/)
})
