import { execFileSync } from 'node:child_process'
import { existsSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { niveau } from './version.mjs'

export const DOSSIER = 'changelog.d'
export const CHANGELOG = 'CHANGELOG.md'
const NON_PUBLIE = '## Non publié'

export const titreSection = (versions, date) => `## api ${versions.api} / applis ${versions.app} - ${date}`

export function decouper(texte) {
  const [tete, ...sections] = texte.split(/^(?=## )/m)
  const i = sections.findIndex((s) => s.split('\n')[0].trim() === NON_PUBLIE)
  if (i < 0) throw new Error(`${CHANGELOG} : section « ${NON_PUBLIE} » introuvable`)
  return { avant: tete + sections.slice(0, i + 1).join(''), publiees: sections.slice(i + 1) }
}

export function sectionEnAttente(texte, publie) {
  const { publiees } = decouper(texte)
  return publiees.length > decouper(publie).publiees.length ? publiees[0] : ''
}

export function regrouper(texte, publie, titre, entrees) {
  if (!entrees.length) return texte
  const { avant, publiees } = decouper(texte)
  const anciennes = sectionEnAttente(texte, publie) ? publiees.slice(1) : publiees
  const groupes = [['Nouveautés', 'minor'], ['Corrections', 'patch']]
    .map(([nom, n]) => [nom, entrees.filter((e) => e.niveau === n)])
    .filter(([, liste]) => liste.length)
    .map(([nom, liste]) => `### ${nom}\n\n${liste.map((e) => e.texte.trim()).join('\n')}\n\n`)
  return `${avant.trimEnd()}\n\n${titre}\n\n${groupes.join('')}${anciennes.join('')}`.replace(/\n*$/, '\n')
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  process.chdir(fileURLToPath(new URL('../..', import.meta.url)))
  const git = (...args) => execFileSync('git', args, { encoding: 'utf8', maxBuffer: 64 << 20 }).trim()
  const depuis = git('log', '-1', '--first-parent', '--format=%H', 'origin/main', '--', '.version')
  const retirees = git('log', '--first-parent', '--diff-filter=D', '--format=', '--name-only', `${depuis}..HEAD`, '--', DOSSIER).split('\n')
  const presentes = readdirSync(DOSSIER).map((f) => `${DOSSIER}/${f}`)
  const fichiers = [...new Set([...retirees, ...presentes])].filter((f) => f.endsWith('.md') && f !== `${DOSSIER}/README.md`)
  const entrees = fichiers.map((f) => {
    const [date, sujet] = git('log', '-1', '--first-parent', '--diff-filter=A', '--format=%ct%x09%s', 'HEAD', '--', f).split('\t')
    const texte = existsSync(f) ? readFileSync(f, 'utf8') : git('show', `${git('log', '-1', '--first-parent', '--diff-filter=D', '--format=%H', 'HEAD', '--', f)}^1:${f}`)
    return { f, date: Number(date), niveau: niveau(sujet ?? '') ?? 'patch', texte }
  }).sort((a, b) => a.date - b.date || a.f.localeCompare(b.f))
  const versions = JSON.parse(readFileSync('.version', 'utf8'))
  const titre = titreSection(versions, new Date().toISOString().slice(0, 10))
  writeFileSync(CHANGELOG, regrouper(readFileSync(CHANGELOG, 'utf8'), git('show', `origin/main:${CHANGELOG}`), titre, entrees))
  for (const f of presentes.filter((p) => fichiers.includes(p))) rmSync(f)
  console.log(`${entrees.length} entrée(s) de ${DOSSIER} regroupée(s) dans ${CHANGELOG}`)
}
