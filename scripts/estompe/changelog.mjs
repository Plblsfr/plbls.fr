import { execFileSync } from 'node:child_process'
import { readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { niveau } from './version.mjs'

export const DOSSIER = 'changelog.d'
export const CHANGELOG = 'CHANGELOG.md'
const NON_PUBLIE = '## Non publié'
const TITRE_MAX = 80
const TEXTE_MAX = 300
export const SUJET_MAX = 24
export const LIGNE_MAX = 140
export const RUBRIQUES = { 'À la une': 'highlights', Nouveauté: 'new', Amélioration: 'improvements', Correction: 'fixes' }

export function separer(ligne) {
  const texte = ligne.replace(/^- \[.\] /, '').replace(/\s*\bNon (?:fait|vérifié) :.*$/, '')
  const [, titre, suite] = texte.match(/^(.+?[.!?])(?:\s+(.*))?$/) ?? [null, texte, '']
  return { titre, suite: suite ?? '' }
}

export function lireEntree(contenu) {
  const erreurs = []
  const [tete, ...reste] = contenu.split(/^(?=## )/m)
  const sections = Object.fromEntries(reste.map((s) => [s.split('\n')[0].slice(3).trim(), s.split('\n').slice(1).join('\n').trim()]))
  if (reste.length !== 2 || !('Note' in sections) || !('Déploiement' in sections)) erreurs.push('deux sections attendues, une fois chacune : « ## Note » et « ## Déploiement »')

  const lignes = tete.trim().split('\n')
  for (const l of lignes) {
    if (!l.startsWith('- [x] ')) { erreurs.push(`ligne attendue au format « - [x] Titre. Ce qui change. » : ${l.slice(0, 60)}`); continue }
    const { titre, suite } = separer(l)
    if (titre.length > TITRE_MAX) erreurs.push(`titre de ${titre.length} caractères, ${TITRE_MAX} au plus : ${titre.slice(0, 60)}…`)
    if (suite.length > TEXTE_MAX) erreurs.push(`texte de ${suite.length} caractères, ${TEXTE_MAX} au plus (hors « Non fait » et « Non vérifié ») : ${titre}`)
  }

  const points = (nom) => {
    const texte = sections[nom] ?? 'Rien'
    if (!texte) erreurs.push(`« ## ${nom} » est vide : écrire « Rien » s'il n'y a rien`)
    return texte === 'Rien' || !texte ? [] : texte.split(/\n(?=\S)/).map((p) => p.trimEnd())
  }
  const note = points('Note').flatMap((p) => {
    const [, rubrique, sujet, texte] = p.match(/^- ([^:]+) : ([^:]+) : (.+)$/) ?? []
    if (!RUBRIQUES[rubrique]) { erreurs.push(`note attendue au format « - ${Object.keys(RUBRIQUES).join(' | ')} : Sujet : texte » : ${p.slice(0, 60)}`); return [] }
    if (sujet.length > SUJET_MAX) erreurs.push(`sujet de note de plus de ${SUJET_MAX} caractères : ${sujet}`)
    if (`${sujet} : ${texte}`.length > LIGNE_MAX) erreurs.push(`ligne de note de plus de ${LIGNE_MAX} caractères : ${p.slice(0, 60)}…`)
    return [{ rubrique: RUBRIQUES[rubrique], texte: `${sujet} : ${texte}` }]
  })
  const deploiement = points('Déploiement').flatMap((p) => {
    const [, moment, texte] = p.match(/^- (Avant|Après) : ([\s\S]+)$/) ?? []
    if (!moment) { erreurs.push(`consigne attendue au format « - Avant : … » ou « - Après : … » : ${p.slice(0, 60)}`); return [] }
    if (texte.split('\n')[0].length > LIGNE_MAX) erreurs.push(`consigne de plus de ${LIGNE_MAX} caractères : ${p.slice(0, 60)}…`)
    return [{ moment, texte }]
  })
  return { erreurs, changelog: tete.trim(), note, deploiement }
}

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

export function entreesEnAttente() {
  const git = (...args) => execFileSync('git', args, { encoding: 'utf8', maxBuffer: 64 << 20 }).trim()
  const depuis = git('log', '-1', '--first-parent', '--format=%H', 'origin/main', '--', '.version')
  const retirees = git('log', '--first-parent', '--diff-filter=D', '--format=', '--name-only', `${depuis}..HEAD`, '--', DOSSIER).split('\n')
  const suivies = git('ls-tree', '-r', '--name-only', 'HEAD', `${DOSSIER}/`).split('\n')
  const fichiers = [...new Set([...retirees, ...suivies])].filter((f) => f.endsWith('.md') && f !== `${DOSSIER}/README.md`)
  return fichiers.map((f) => {
    const [date, sujet] = git('log', '-1', '--first-parent', '--diff-filter=A', '--format=%ct%x09%s', 'HEAD', '--', f).split('\t')
    const contenu = git('show', suivies.includes(f) ? `HEAD:${f}` : `${git('log', '-1', '--first-parent', '--diff-filter=D', '--format=%H', 'HEAD', '--', f)}^1:${f}`)
    const { erreurs, changelog, note, deploiement } = lireEntree(contenu)
    if (erreurs.length) throw new Error(`${f} : ${erreurs.join(' ; ')}`)
    return { f, date: Number(date), niveau: niveau(sujet ?? '') ?? 'patch', texte: changelog, note, deploiement }
  }).sort((a, b) => a.date - b.date || a.f.localeCompare(b.f))
}

const presentes = () => readdirSync(DOSSIER).filter((f) => f.endsWith('.md') && f !== 'README.md').map((f) => `${DOSSIER}/${f}`)

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  process.chdir(fileURLToPath(new URL('../..', import.meta.url)))
  if (process.argv[2] === '--verifier') {
    const erreurs = presentes().flatMap((f) => lireEntree(readFileSync(f, 'utf8')).erreurs.map((e) => `::error file=${f}::${f} : ${e}`))
    for (const e of erreurs) console.log(e)
    if (erreurs.length) { console.log(`Format : ${DOSSIER}/README.md`); process.exit(1) }
    console.log(`Entrées de ${DOSSIER} conformes`)
  } else {
    const entrees = entreesEnAttente()
    const versions = JSON.parse(readFileSync('.version', 'utf8'))
    const titre = titreSection(versions, new Date().toISOString().slice(0, 10))
    const publie = execFileSync('git', ['show', `origin/main:${CHANGELOG}`], { encoding: 'utf8', maxBuffer: 64 << 20 }).trim()
    writeFileSync(CHANGELOG, regrouper(readFileSync(CHANGELOG, 'utf8'), publie, titre, entrees))
    for (const f of presentes()) rmSync(f)
    console.log(`${entrees.length} entrée(s) de ${DOSSIER} regroupée(s) dans ${CHANGELOG}`)
  }
}
