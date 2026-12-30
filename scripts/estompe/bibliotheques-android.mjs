import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { copyFileSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const CORE = new URL('../../apps/estompe/crates/core/src/', import.meta.url)

export const PAQUETS = [
  { source: 'ia/moteur.rs', garder: /(^|\/)lib(llama|mtmd|ggml|ggml-base|ggml-cpu-[^/]+)\.so$/, attendues: ['libllama.so', 'libmtmd.so', 'libggml.so', 'libggml-base.so'] },
  { source: 'dictee.rs', garder: /(^|\/)arm64-v8a\/lib(onnxruntime|sherpa-onnx-c-api)\.so$/, attendues: ['libonnxruntime.so', 'libsherpa-onnx-c-api.so'] },
]

export function lirePaquet(source) {
  const rust = readFileSync(new URL(source, CORE), 'utf8')
  const bloc = rust.match(/#\[cfg\((?:all\()?target_os = "android"[^\n]*\n(?:pub fn paquet|const PAQUET)[\s\S]*?url: "([^"]+)"[\s\S]*?sha256: "([0-9a-f]{64})"/)
  if (!bloc) throw new Error(`${source} : paquet Android introuvable`)
  return { url: bloc[1], sha256: bloc[2] }
}

async function telecharger({ source, garder, attendues }, cible) {
  const { url, sha256 } = lirePaquet(source)
  const r = await fetch(url)
  if (!r.ok) throw new Error(`${url} : HTTP ${r.status}`)
  const donnees = Buffer.from(await r.arrayBuffer())
  if (createHash('sha256').update(donnees).digest('hex') !== sha256) throw new Error(`${url} : somme SHA-256 inattendue`)
  const dossier = mkdtempSync(join(tmpdir(), 'bibliotheques-'))
  try {
    const archive = join(dossier, 'archive')
    writeFileSync(archive, donnees)
    execFileSync('tar', ['-xf', archive, '-C', dossier])
    const fichiers = readdirSync(dossier, { recursive: true }).filter((f) => garder.test(f))
    const absente = attendues.find((n) => !fichiers.some((f) => basename(f) === n))
    if (absente) throw new Error(`${url} : ${absente} absent`)
    for (const f of fichiers) copyFileSync(join(dossier, f), join(cible, basename(f)))
  } finally {
    rmSync(dossier, { recursive: true, force: true })
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const cible = process.argv[2]
  if (!cible) { console.error('usage : bibliotheques-android.mjs <dossier>'); process.exit(1) }
  rmSync(cible, { recursive: true, force: true })
  mkdirSync(cible, { recursive: true })
  await Promise.all(PAQUETS.map((p) => telecharger(p, cible)))
}
