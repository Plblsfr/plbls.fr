import { execFileSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const api = (chemin) => execFileSync('gh', ['api', `repos/${process.env.GITHUB_REPOSITORY}/actions/artifacts${chemin}`], { maxBuffer: 2 ** 31 - 1 })

export const utilisable = ({ expired, workflow_run: run }) =>
  !expired && run.head_repository_id === run.repository_id && ['develop', 'main'].includes(run.head_branch)

export const trouver = (nom) => JSON.parse(api(`?name=${nom}&per_page=100`)).artifacts.find(utilisable)

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [dossier, ...noms] = process.argv.slice(2)
  mkdirSync(dossier, { recursive: true })
  for (const nom of noms) {
    const artefact = trouver(nom)
    if (!artefact) throw new Error(`artefact ${nom} introuvable`)
    const archive = join(tmpdir(), `${nom}.zip`)
    writeFileSync(archive, api(`/${artefact.id}/zip`))
    execFileSync('unzip', ['-qo', archive, '-d', dossier])
    console.log(`${nom} : ${artefact.size_in_bytes} octets dans ${dossier}`)
  }
}
