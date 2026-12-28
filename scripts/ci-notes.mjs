import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { composantsModifies } from './ci-plan.mjs'
import { versionsParComposant } from './ci-retention.mjs'
import { CHANGELOG, sectionEnAttente } from './estompe/changelog.mjs'

function entree(ligne) {
  const texte = ligne.replace(/^- \[.\] /, '').replace(/\s*\bNon (?:fait|vérifié) :.*$/, '')
  const [, titre, suite] = texte.match(/^(.+?[.!?])(?:\s+(.*))?$/) ?? [null, texte, '']
  return `- **${titre}**${suite ? ` ${suite}` : ''}`
}

export function notes(section, composants) {
  const corps = section.split('\n').slice(1).map((l) => (l.startsWith('- [') ? entree(l) : l.replace(/^### /, '## '))).join('\n').trim()
  const lignes = composants.map(({ nom, version, images, depreciee }) =>
    `| ${nom} | ${version} | ${images.map((i) => `\`ghcr.io/plblsfr/${i}:${version}\``).join('<br>')} | ${depreciee ?? ''} |`)
  return [
    corps || 'Aucun changement visible.',
    ...(lignes.length ? [`## Versions livrées\n\n| Composant | Version | Image | Dépréciée |\n|---|---|---|---|\n${lignes.join('\n')}`] : []),
  ].join('\n\n') + '\n'
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const base = process.argv[2]
  if (!base) throw new Error('usage : ci-notes.mjs <révision de main avant la livraison>')
  const publie = execFileSync('git', ['show', `${base}:${CHANGELOG}`], { encoding: 'utf8', maxBuffer: 64 << 20 })
  const versions = versionsParComposant(execFileSync('git', ['tag'], { encoding: 'utf8' }).split('\n'))
  const composants = composantsModifies(base).map((c) => ({ ...c, depreciee: versions[c.nom]?.filter((v) => v !== c.version)[1] }))
  process.stdout.write(notes(sectionEnAttente(readFileSync(CHANGELOG, 'utf8'), publie), composants))
}
