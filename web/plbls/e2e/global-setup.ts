import { execFileSync, spawn, type ChildProcess } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

export const E2E = {
  api: 'http://localhost:18080',
  app: 'http://localhost:4173',
}

const PG = process.env.E2E_DATABASE_URL ?? ''
const LIVEKIT = process.env.E2E_LIVEKIT_BIN ?? ''
const BASE = PG || 'postgres://postgres:p@127.0.0.1:55432/estompe'

export function sql(requete: string) {
  const args = ['-v', 'ON_ERROR_STOP=1', '-Atc', requete]
  return (PG ? execFileSync('psql', [PG, ...args]) : execFileSync('docker', ['exec', 'estompe-e2e-pg', 'psql', '-U', 'postgres', 'estompe', ...args])).toString().trim()
}

const root = resolve(import.meta.dirname, '..', '..', '..')
const reglages = Object.fromEntries([...readFileSync(join(root, 'plbls.env'), 'utf8').matchAll(/^([A-Z_]+)=(.*)$/gm)].map((m) => [m[1], m[2]]).filter(([cle, valeur]) => !valeur.includes('://') && !/^DATABASE_(USER|PASSWORD)$/.test(cle)))
const procs: ChildProcess[] = []
let livekit: ChildProcess | undefined
let tmp = ''

async function attendre(pret: () => boolean | Promise<boolean>, quoi: string, ms = 60_000) {
  const end = Date.now() + ms
  while (Date.now() < end) {
    try { if (await pret()) return } catch { /* pas encore prêt */ }
    await new Promise((r) => setTimeout(r, 300))
  }
  throw new Error(`${quoi} ne répond pas`)
}

/** Démarre PostgreSQL et LiveKit (Docker, ou `E2E_DATABASE_URL` et `E2E_LIVEKIT_BIN`), le faux gateway (et faux aegis), le vrai backend et le build du front. */
export default async function setup() {
  tmp = mkdtempSync(join(tmpdir(), 'estompe-e2e-'))
  execFileSync('cargo', ['build', '-p', 'estompe-api'], { cwd: root, stdio: 'inherit' })
  const bin = join(resolve(root, process.env.CARGO_TARGET_DIR ?? 'target'), 'debug/estompe-api')

  if (PG) {
    const admin = new URL(PG)
    const base = admin.pathname.slice(1)
    if (base !== 'estompe') throw new Error("E2E_DATABASE_URL doit viser une base jetable nommée « estompe » : elle est recréée à chaque lancement")
    admin.pathname = '/postgres'
    execFileSync('psql', [admin.href, '-v', 'ON_ERROR_STOP=1', '-c', 'DROP DATABASE IF EXISTS estompe WITH (FORCE)', '-c', 'CREATE DATABASE estompe'], { stdio: 'ignore' })
  } else {
    execFileSync('docker', ['rm', '-f', 'estompe-e2e-pg'], { stdio: 'ignore' })
    execFileSync('docker', ['run', '-d', '--rm', '--name', 'estompe-e2e-pg', '-p', '55432:5432', '-e', 'POSTGRES_PASSWORD=p', '-e', 'POSTGRES_DB=estompe', 'postgres:17-alpine'], { stdio: 'ignore' })
    await attendre(() => { sql('SELECT 1'); return true }, 'PostgreSQL')
  }

  // Vrai serveur LiveKit (réseau de l'hôte : le navigateur de test joint 127.0.0.1) ; les webhooks vont vers le vrai backend.
  const lkConfig = `port: 7880
rtc:
  tcp_port: 7881
  port_range_start: 50000
  port_range_end: 50100
  node_ip: 127.0.0.1
  use_external_ip: false
keys:
  k: ${'x'.repeat(32)}
webhook:
  api_key: k
  urls:
    - http://127.0.0.1:18080/voice/webhook
`
  if (LIVEKIT) {
    writeFileSync(join(tmp, 'livekit.yaml'), lkConfig)
    livekit = spawn(LIVEKIT, ['--config', join(tmp, 'livekit.yaml')], { stdio: 'ignore' })
  } else {
    execFileSync('docker', ['rm', '-f', 'estompe-e2e-lk'], { stdio: 'ignore' })
    execFileSync('docker', ['run', '-d', '--rm', '--name', 'estompe-e2e-lk', '--network', 'host', '-e', `LIVEKIT_CONFIG=${lkConfig}`, 'livekit/livekit-server:v1.13.11'], { stdio: 'ignore' })
  }

  procs.push(spawn('node', [join(import.meta.dirname, 'fake-gateway.mjs')], { stdio: 'inherit' }))
  procs.push(
    spawn(bin, [], {
      stdio: process.env.E2E_LOGS ? 'inherit' : 'ignore',
      env: {
        ...reglages,
        ...process.env,
        LISTEN_ADDR: '127.0.0.1:18080',
        DATABASE_URL: `${BASE}?sslmode=disable`,
        GATEWAY_URL: 'http://127.0.0.1:19000',
        GATEWAY_COOKIE: '__Secure-plbls_sid',
        LISTENBRAINZ_URL: 'http://127.0.0.1:9',
        LISTENBRAINZ_LABS_URL: 'http://127.0.0.1:9',
        ALLOWED_ORIGINS: E2E.app,
        AEGIS_URL: 'http://127.0.0.1:19000',
        AEGIS_RESOURCES_URL: 'http://127.0.0.1:18080',
        AEGIS_TOKEN_ESTOMPE: 'jeton-de-test',
        DATA_DIR: join(tmp, 'data'),
        LIVEKIT_URL: 'ws://127.0.0.1:7880',
        LIVEKIT_API_URL: 'http://127.0.0.1:7880',
        LIVEKIT_API_KEY: 'k',
        LIVEKIT_API_SECRET: 'x'.repeat(32),
        LIVEKIT_ALLOW_VIDEO: 'true',
      },
    }),
  )
  await attendre(async () => (await fetch(`${E2E.api}/readyz`)).ok, E2E.api, 90_000)
  return async () => {
    procs.forEach((p) => p.kill())
    livekit?.kill('SIGKILL')
    const conteneurs = [...(PG ? [] : ['estompe-e2e-pg']), ...(LIVEKIT ? [] : ['estompe-e2e-lk'])]
    if (conteneurs.length) execFileSync('docker', ['rm', '-f', ...conteneurs], { stdio: 'ignore' })
    rmSync(tmp, { recursive: true, force: true })
  }
}
