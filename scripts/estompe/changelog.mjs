import { execFileSync } from 'node:child_process'
import { readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

export const DOSSIER = 'changelog.d'
export const CHANGELOG = 'CHANGELOG.md'

export const titreSection = (versions, date) => `## api ${versions.api} / applis ${versions.app} - ${date}`

export function ajouterSection(texte, titre, entrees) {
  if (!entrees.length) return texte
  const section = `${titre}\n\n${entrees.map((e) => e.trim()).join('\n')}\n\n`
  const lignes = texte.split('\n')
  const nonPublie = lignes.findIndex((l) => l.trim() === '## Non publié')
  if (nonPublie < 0) throw new Error(`${CHANGELOG} : section « ## Non publié » introuvable`)
  const suivante = lignes.findIndex((l, i) => i > nonPublie && l.startsWith('## '))
  const avant = lignes.slice(0, suivante < 0 ? lignes.length : suivante).join('\n').replace(/\n*$/, '\n\n')
  const apres = suivante < 0 ? '' : lignes.slice(suivante).join('\n')
  return (avant + section + apres).replace(/\n*$/, '\n')
}

export function ordonner(fichiers, arrivees) {
  const rang = new Map(arrivees.map((f, i) => [f, i]))
  return [...fichiers].sort((a, b) => (rang.get(a) ?? Infinity) - (rang.get(b) ?? Infinity) || a.localeCompare(b))
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  process.chdir(fileURLToPath(new URL('../..', import.meta.url)))
  if (process.argv.includes('--fichiers')) {
    console.log([CHANGELOG, DOSSIER].join('\n'))
  } else {
    const fichiers = readdirSync(DOSSIER).filter((f) => f.endsWith('.md') && f !== 'README.md').map((f) => `${DOSSIER}/${f}`)
    const revision = process.argv.slice(2).find((a) => !a.startsWith('--')) ?? 'HEAD'
    const arrivees = execFileSync('git', ['log', '--first-parent', '--reverse', '--diff-filter=A', '--format=', '--name-only', revision, '--', DOSSIER], { encoding: 'utf8' })
      .split('\n').filter(Boolean)
    const entrees = ordonner(fichiers, [...new Set(arrivees.reverse())].reverse())
    if (entrees.length) {
      const versions = JSON.parse(readFileSync('.version', 'utf8'))
      const titre = titreSection(versions, new Date().toISOString().slice(0, 10))
      writeFileSync(CHANGELOG, ajouterSection(readFileSync(CHANGELOG, 'utf8'), titre, entrees.map((f) => readFileSync(f, 'utf8'))))
      for (const f of entrees) rmSync(f)
    }
    console.log(`${entrees.length} entrée(s) de ${DOSSIER} regroupée(s) dans ${CHANGELOG}`)
  }
}
