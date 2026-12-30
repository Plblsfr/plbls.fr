import { test } from 'node:test'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const SCRIPT = fileURLToPath(new URL('configurer.sh', import.meta.url))

function jouer(t, commandes, reponses = '') {
  const d = mkdtempSync(join(tmpdir(), 'configurer-'))
  t.after(() => rmSync(d, { recursive: true }))
  return (suite = commandes, saisie = reponses) => {
    const r = spawnSync('bash', ['-c', `. "${SCRIPT}"; CONF=${d}/conf SAUVEGARDES=${d}/copies; cd ${d}\n${suite}`], { encoding: 'utf8', input: saisie })
    return { d, code: r.status, sortie: r.stdout + r.stderr }
  }
}

test('un serveur est en service dès qu’un conteneur autre que Coolify existe, ou si Docker est arrêté avec des données', (t) => {
  const etat = (noms, extra = '') => jouer(t)(`docker() { case "$*" in info) ;; *-q*) printf '%s' '${noms}' ;; *) printf '${noms}\\n' ;; esac; }; ss() { :; }; ${extra}\nif est_en_service; then echo OUI; else echo NON; fi`).sortie.trim()
  assert.equal(etat(''), 'NON')
  assert.equal(etat('coolify\\ncoolify-db'), 'NON')
  assert.equal(etat('coolify\\nweb'), 'OUI')
  assert.equal(etat('', 'ss() { echo LISTEN; }'), 'OUI')
  assert.equal(etat('', 'docker_repond() { false; }; ls() { echo abc; }'), 'OUI')
})

test('en service, un changement risqué n’est que signalé et un changement délicat demande un oui', (t) => {
  const lancer = jouer(t)
  const faire = (niveau, reponse, mode = 'appliquer=oui en_service=oui') => lancer(`${mode}; reparer ${niveau} X echo EXECUTE`, reponse).sortie.includes('EXECUTE')
  assert.equal(faire('sur', ''), true)
  assert.equal(faire('choix', ''), false)
  assert.equal(faire('choix', '\n'), false)
  assert.equal(faire('choix', 'o\n'), true)
  assert.equal(faire('neuf', 'o\n'), false)
  assert.equal(faire('neuf', '', 'appliquer=oui en_service=non'), true)
  assert.equal(faire('sur', '', 'appliquer=non en_service=non'), false)
})

test('un fichier différent n’est remplacé qu’après un oui, et l’ancien est gardé', (t) => {
  const lancer = jouer(t)
  const { d } = lancer('echo neuf > source; echo ancien > cible')
  const poser = (mode, reponse) => { lancer(`appliquer=${mode}; poser source "$PWD/cible" 644`, reponse); return readFileSync(join(d, 'cible'), 'utf8').trim() }
  assert.equal(poser('non', 'o\n'), 'ancien')
  assert.equal(poser('oui', ''), 'ancien')
  assert.equal(existsSync(join(d, 'copies')), false)
  assert.equal(poser('oui', 'o\n'), 'neuf')
  const copie = readdirSync(join(d, 'copies'), { recursive: true }).find((f) => f.endsWith('/cible'))
  assert.equal(readFileSync(join(d, 'copies', copie), 'utf8').trim(), 'ancien')
})

test('une réponse est contrôlée, gardée telle quelle et jamais redemandée', (t) => {
  const lancer = jouer(t)
  const question = `if [ -f "$CONF" ]; then . "$CONF"; fi; demander X Question '' '/[^[:space:]]+'; echo "=$X="`
  const refus = lancer(question, '')
  assert.notEqual(refus.code, 0)
  assert.match(refus.sortie, /pas de réponse pour X/)
  assert.match(lancer(question, 'relatif\n/a$(id)b\n').sortie, /Réponse refusée[\s\S]*=\/a\$\(id\)b=/)
  assert.match(lancer(question, '').sortie, /^=\/a\$\(id\)b=$/m)
})

test('les réseaux attendus viennent des composes', (t) => {
  const { sortie } = jouer(t)(`docker() { case "$*" in "network ls"*|info) ;; *) false ;; esac; }; MEDIAS_NETWORK=medias-test PROXY_NETWORK=proxy-test; etape_reseaux`)
  for (const n of ['plbls-net', 'postgres-net', 'redis-net', 'prive-net', 'medias-test', 'proxy-test']) assert.match(sortie, new RegExp(`manque   Réseau ${n}\\n`))
})

test('l’agent n’est posé que si Sentinelle est déployée, dans une version qui le connaît', (t) => {
  const reponse = (code) => jouer(t)(`curl() { printf '${code}'; [ ${code} != 000 ]; }; systemctl() { :; }; etape_sentinelle`).sortie
  assert.match(reponse('000'), /pas encore déployée/)
  assert.match(reponse('404'), /plus ancienne/)
  for (const code of ['000', '404']) assert.doesNotMatch(reponse(code), /manque/)
  assert.match(reponse('405'), /manque {3}\/opt\/sentinelle-vps\/commandes\.jq/)
})
