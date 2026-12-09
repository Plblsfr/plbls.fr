// Télécharge ffmpeg (build LGPL de BtbN, sans libx264 : l'export réencode avec les encodeurs matériels) dans windows/src-tauri/binaries/,
// d'où tauri.windows.conf.json et l'installeur de l'app native (natif/installeur/estompe-natif.nsi) l'embarquent. Sans effet hors build
// Windows ou si le fichier est déjà là.
import { createHash } from 'node:crypto'
import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, copyFileSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

// Version épinglée dans ffmpeg.json : pour la changer, y mettre un autobuild BtbN encore publié, son archive et sa somme (sha256sum de l'archive).
const { tag, archive, sha256 } = JSON.parse(readFileSync(join(import.meta.dirname, 'ffmpeg.json'), 'utf8'))
const SOURCES = [
  `https://github.com/Plblsfr/plbls.fr/releases/download/ffmpeg-${tag}/${archive}`,
  `https://github.com/BtbN/FFmpeg-Builds/releases/download/${tag}/${archive}`,
]
const dest = join(import.meta.dirname, '..', 'src-tauri', 'binaries', 'ffmpeg.exe')

if (process.env.TAURI_ENV_PLATFORM !== 'windows' || existsSync(dest)) process.exit(0)
const tmp = mkdtempSync(join(tmpdir(), 'ffmpeg-'))
try {
  const zip = join(tmp, 'ffmpeg.zip')
  const echecs = []
  let data
  for (const url of SOURCES) {
    const res = await fetch(url)
    if (res.ok) {
      data = Buffer.from(await res.arrayBuffer())
      break
    }
    echecs.push(`${url} : HTTP ${res.status}`)
  }
  if (!data) throw new Error(`téléchargement de ffmpeg impossible :\n${echecs.join('\n')}`)
  const sha = createHash('sha256').update(data).digest('hex')
  if (sha !== sha256) throw new Error(`somme SHA-256 de ffmpeg inattendue : ${sha} (attendue ${sha256})`)
  writeFileSync(zip, data)
  if (process.platform === 'win32') {
    const tar = join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'tar.exe')
    execFileSync(tar, ['-xf', zip, '-C', tmp, '--strip-components', '2', '*/bin/ffmpeg.exe'])
  } else {
    execFileSync('unzip', ['-q', '-j', zip, '*/bin/ffmpeg.exe', '-d', tmp])
  }
  mkdirSync(join(dest, '..'), { recursive: true })
  copyFileSync(join(tmp, 'ffmpeg.exe'), dest)
} finally {
  rmSync(tmp, { recursive: true, force: true })
}
