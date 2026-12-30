import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { basename } from 'node:path'
import { fileURLToPath } from 'node:url'
import { horsTests, ignore } from './check-adresses.mjs'
import { lireEnv } from './estompe/tauri-adresses.mjs'

const racine = new URL('..', import.meta.url)
const lire = (f) => readFileSync(new URL(f, racine), 'utf8')
const lister = (...motifs) => execFileSync('git', ['ls-files', '--cached', '--others', '--exclude-standard', ...motifs], { cwd: racine, encoding: 'utf8' }).trim().split('\n')
const NOM = '[A-Z][A-Z0-9]*_?[A-Z0-9_]*'
export const COMPOSES = ['applis', 'medias', 'socle'].map((d) => `:(glob)deploy/${d}/*.yml`)
const COURTS = { 'auth-gateway': 'security' }
const RENOMMEES = { sentinelle: ['DATABASE_USER', 'DATABASE_PASSWORD'] }

export const nomCourt = (service) => COURTS[service] ?? service.replace(/-api$/, '')

export function lireVariables(texte) {
  const variables = new Map()
  let courante
  for (const [i, ligne] of texte.split('\n').entries()) {
    if (!ligne.trim() || ligne.startsWith('#')) continue
    const nom = ligne.match(/^\[([A-Z][A-Z0-9_]+)\]$/)?.[1]
    if (nom) {
      if (variables.has(nom)) throw new Error(`ligne ${i + 1} : ${nom} est écrite deux fois`)
      courante = { role: '', services: null, secret: false, facultative: false, externe: false, perte: '', si_changee: '', rotation_jours: 0 }
      variables.set(nom, courante)
      continue
    }
    const champ = ligne.match(/^(?:(role|perte|si_changee) = ("[^"\\]+")|(rotation_jours) = ([1-9]\d*)|(services) = (\[(?:"[a-z0-9-]+"(?:, "[a-z0-9-]+")*)?\])|(secret|facultative|externe) = (true))$/)?.filter(Boolean)
    if (!courante || !champ) throw new Error(`ligne ${i + 1} : champ inconnu ou mal écrit : ${ligne}`)
    courante[champ[1]] = JSON.parse(champ[2])
  }
  for (const [nom, v] of variables) if (!v.role || !v.services) throw new Error(`${nom} : role et services sont obligatoires`)
  for (const [nom, v] of variables) if (v.rotation_jours && (!v.secret || v.perte)) throw new Error(`${nom} : rotation_jours est réservée à un secret qu'on change sans perte`)
  return variables
}

export function sources() {
  const env = lireEnv()
  const composes = Object.fromEntries(lister(...COMPOSES).map((f) => [nomCourt(basename(f, '.yml')), lire(f)]))
  const lecteurs = new Map()
  const ajouter = (nom, service) => lecteurs.set(nom, (lecteurs.get(nom) ?? new Set()).add(service))
  const avecDefaut = new Set()
  const obligatoires = new Set()
  const libres = Object.keys(composes).filter((s) => /^ {4}env_file: /m.test(composes[s]))
  for (const service of libres) if (service !== 'web') ajouter('RUST_LOG', service)
  for (const [service, texte] of Object.entries(composes)) {
    for (const [, nom] of texte.matchAll(new RegExp(`^\\s+- (${NOM})$`, 'gm'))) ajouter(nom, service)
    for (const [, nom, suite] of texte.matchAll(new RegExp(`\\$\\{(${NOM})(:[-?]|\\})?`, 'g'))) {
      ajouter(nom, service)
      if (suite === ':-') avecDefaut.add(nom)
      if (suite === ':?' || suite === '}') obligatoires.add(nom)
    }
  }
  const exemples = new Map(lister('deploy/**/.env.example', 'deploy/.env.example').flatMap((f) => [...lire(f).matchAll(new RegExp(`^(?:# )?(${NOM})=(.*)$`, 'gm'))]).map((m) => [m[1], m[2]]))
  const code = new Map()
  for (const f of lister('api/**/*.rs').filter((f) => !ignore(f) && !f.startsWith('api/commun/'))) {
    const service = f.startsWith('api/estompe/dictee/') ? 'dictee' : f.split('/')[1]
    for (const [, nom] of horsTests(lire(f)).matchAll(new RegExp(`"(${NOM})"`, 'g')))
      if (!RENOMMEES[service]?.includes(nom)) code.set(nom, (code.get(nom) ?? new Set()).add(service))
  }
  return { env, services: Object.keys(composes), libres, lecteurs, avecDefaut, obligatoires, exemples, code }
}

export function verifier(variables, { env, services, libres, lecteurs, avecDefaut, obligatoires, exemples, code }) {
  const erreurs = []
  const connues = new Set([...Object.keys(env), ...lecteurs.keys(), ...exemples.keys()])
  for (const nom of connues) if (!variables.has(nom)) erreurs.push(`${nom} : absente de variables.toml`)
  for (const [nom, v] of variables) {
    if (!connues.has(nom)) {
      erreurs.push(`${nom} : plus utilisée, à retirer de variables.toml`)
      continue
    }
    const inconnus = v.services.filter((s) => !services.includes(s))
    if (inconnus.length) erreurs.push(`${nom} : service inconnu : ${inconnus.join(', ')}`)
    const lus = new Set([...(lecteurs.get(nom) ?? []), ...(code.get(nom) ?? [])])
    const oublies = [...lus].filter((s) => !v.services.includes(s))
    if (oublies.length) erreurs.push(`${nom} : lue aussi par ${oublies.join(', ')}`)
    const commune = nom in env
    if (!commune) {
      const enTrop = v.services.filter((s) => !libres.includes(s) && !lecteurs.get(nom)?.has(s))
      if (enTrop.length) erreurs.push(`${nom} : pas transmise par le compose de ${enTrop.join(', ')}`)
    }
    if (commune && v.secret) erreurs.push(`${nom} : écrite dans plbls.env, donc pas secrète`)
    const facultative = !obligatoires.has(nom) && (commune ? !env[nom] : avecDefaut.has(nom) || !exemples.get(nom))
    if (facultative !== v.facultative) erreurs.push(`${nom} : ${facultative ? 'ajouter' : 'retirer'} facultative = true`)
  }
  return erreurs
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const erreurs = verifier(lireVariables(lire('variables.toml')), sources())
  if (erreurs.length) {
    console.error(`variables.toml ne correspond plus au dépôt (deploy/README.md, « Ajouter une variable ») :\n${erreurs.map((e) => `  ${e}`).join('\n')}`)
    process.exit(1)
  }
  console.log('variables.toml : à jour')
}
