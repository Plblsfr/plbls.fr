import { test } from 'node:test'
import assert from 'node:assert/strict'
import { execFile, execFileSync } from 'node:child_process'
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const SCRIPT = fileURLToPath(new URL('vps.sh', import.meta.url))
const evenement = (id, message) => JSON.stringify({ SYSLOG_IDENTIFIER: id, __REALTIME_TIMESTAMP: '1798452116095834', MESSAGE: message })

test('le VPS envoie ses connexions et ses changements, une seule fois', async (t) => {
  try { execFileSync('jq', ['--version']) } catch { return t.skip('jq absent') }
  const d = mkdtempSync(join(tmpdir(), 'vps-'))
  const ecrire = (chemin, texte) => { mkdirSync(join(d, chemin, '..'), { recursive: true }); writeFileSync(join(d, chemin), texte) }
  const recus = []
  let statut = 204
  const serveur = createServer((q, r) => {
    let corps = ''
    q.on('data', (c) => { corps += c }).on('end', () => { recus.push({ jeton: q.headers.authorization, lignes: JSON.parse(corps) }); r.writeHead(statut).end() })
  })
  await new Promise((ok) => serveur.listen(0, '127.0.0.1', ok))
  t.after(() => { serveur.close(); rmSync(d, { recursive: true }) })

  ecrire('faux/journalctl', `#!/bin/sh\ncase "$*" in *--cursor-file*--since*|*--since*--cursor-file*) exit 1;; esac\nfor a; do case $a in --cursor-file=*) echo c > "\${a#*=}";; esac; done\ncat ${d}/journal\n`)
  ecrire('faux/ss', `#!/bin/sh\ncat ${d}/ports\n`)
  chmodSync(join(d, 'faux/journalctl'), 0o755)
  chmodSync(join(d, 'faux/ss'), 0o755)
  ecrire('racine/etc/passwd', 'root:x:0:0::/root:/bin/bash\n')
  ecrire('racine/etc/shadow', 'root:$6$a:1::::::\n')
  ecrire('racine/etc/group', 'root:x:0:\nsudo:x:27:bob\n')
  ecrire('racine/root/.ssh/authorized_keys', 'ssh-ed25519 A\n')
  ecrire('racine/etc/crontab', '# rien\n')
  mkdirSync(join(d, 'etat'))
  ecrire('journal', '')
  const PORT = 'tcp LISTEN 0 128 0.0.0.0:22 0.0.0.0:* users:(("sshd",pid=1,fd=3))\n'
  ecrire('ports', PORT)

  const lancer = () => new Promise((ok) => {
    execFile(SCRIPT, { env: { ...process.env, PATH: `${d}/faux:${process.env.PATH}`, SENTINELLE_TOKEN: 'j', SENTINELLE_URL: `http://127.0.0.1:${serveur.address().port}`, STATE_DIRECTORY: join(d, 'etat'), SENTINELLE_RACINE: join(d, 'racine'), no_proxy: '127.0.0.1' } }, (e, _, err) => ok({ code: e?.code ?? 0, err }))
  })
  const dernieres = async () => {
    recus.length = 0
    const r = await lancer()
    assert.equal(r.code, 0, r.err)
    return recus.flatMap((x) => x.lignes).filter((l) => l.target !== 'battement').map((l) => [l.level, l.message, l.objet ?? l.principales])
  }

  assert.deepEqual(await dernieres(), [['INFO', 'surveillance commencée', '5 éléments, 1 ports']])
  assert.equal(recus[0].jeton, 'Bearer j')
  assert.deepEqual(await dernieres(), [])

  ecrire('racine/etc/passwd', 'root:x:0:0::/root:/bin/bash\neve:x:0:0::/home/eve:/bin/bash\n')
  ecrire('racine/root/.ssh/authorized_keys', 'ssh-ed25519 A\nssh-ed25519 B\n')
  rmSync(join(d, 'racine/etc/crontab'))
  ecrire('ports', `${PORT}tcp LISTEN 0 1 *:4444 *:* users:(("nc",pid=9,fd=3))\ntcp LISTEN 0 1 127.0.0.1:5432 0.0.0.0:*\nudp UNCONN 0 0 0.0.0.0:51000 0.0.0.0:*\n`)
  ecrire('journal', [
    evenement('sshd-session', 'Accepted publickey for root from 203.0.113.7 port 50022 ssh2: ED25519 SHA256:x'),
    evenement('sshd', 'Connection closed by invalid user from 9.9.9.9 port 1 198.51.100.4 port 4000 [preauth]'),
    evenement('sshd', 'Disconnected from authenticating user root 198.51.100.4 port 4001 [preauth]'),
    evenement('sshd', [...Buffer.from('Connection closed by invalid user \u0001 198.51.100.5 port 4001 [preauth]')]),
    evenement('sudo', '     bob : TTY=pts/0 ; PWD=/home/bob ; USER=root ; COMMAND=/usr/bin/mysql -psecret'),
    evenement('sudo', '     eve : user NOT in sudoers ; TTY=pts/1 ; PWD=/ ; USER=root ; COMMAND=/bin/sh'),
    evenement('sudo', 'pam_unix(sudo:session): session opened for user root(uid=0) by bob(uid=1000)'),
  ].join('\n'))

  statut = 503
  assert.notEqual((await lancer()).code, 0)
  statut = 204
  const vues = await dernieres()
  assert.ok(!JSON.stringify(recus).includes('secret'))
  assert.deepEqual(new Set(vues.map(String)), new Set([
    ['WARN', 'ajout : compte', 'eve (uid 0)'],
    ['WARN', 'changement : clés SSH autorisées', '/root/.ssh/authorized_keys'],
    ['WARN', 'retrait : fichier sensible', '/etc/crontab'],
    ['WARN', 'ajout : port ouvert', '*:4444/tcp (nc)'],
    ['INFO', 'connexion SSH', 'root'],
    ['INFO', 'commande sudo', 'bob'],
    ['WARN', 'commande sudo refusée', 'eve'],
    ['INFO', 'connexions SSH ratées', '198.51.100.4 (2), 198.51.100.5 (1)'],
  ].map(String)))
  ecrire('journal', '')
  ecrire('ports', PORT)
  assert.deepEqual(await dernieres(), [])
  assert.ok(existsSync(join(d, 'etat/curseur')) && readFileSync(join(d, 'etat/ports'), 'utf8').includes('4444'))
})
