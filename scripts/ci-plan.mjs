import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { appendFileSync, existsSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { trouver } from './ci-artefact.mjs'
import { MEDIAS, SERVICES_RUST } from './estompe/version.mjs'

const CARGO = ['Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml']
const NPM = ['package.json', 'package-lock.json', '.nvmrc', 'packages/deepmerge/**']
const WEB = ['web/plbls/**', 'web/socle/**', 'web/apps/**']
const SANS_MD = '!**/*.md'
const CI = ['.github/workflows/ci.yml', 'scripts/ci-plan.mjs']
const CI_NATIF = ['.github/workflows/_natif.yml']
const SANS_CADENCE = '!apps/*/*/ci/cadence.json'
const CI_IMAGE = ['.github/workflows/_image.yml', 'scripts/ci-essai-image.sh', 'scripts/ci-essai-page.mjs', 'scripts/ci-essai-cross-seed.mjs']

const imageRust = (dossier, plus = []) => ({
  dockerfile: `${dossier}/Dockerfile`,
  chemins: [...CARGO, '.dockerignore', 'plbls.env', 'api/commun/**', `${dossier}/**`, ...plus],
})

export const IMAGES = {
  ...Object.fromEntries(SERVICES_RUST.map((s) => [s, imageRust(`api/${s}`)])),
  vigie: imageRust('api/vigie', [...NPM, 'tsconfig.base.json', 'packages/**', 'web/vigie/**']),
  taniere: imageRust('api/taniere', [...NPM, 'tsconfig.base.json', 'packages/**', 'web/taniere/**', 'web/socle/**', 'web/apps/**', '.version']),
  estompe: imageRust('api/estompe'),
  'estompe-dictee': imageRust('api/estompe/dictee'),
  ...Object.fromEntries(MEDIAS.map((s) => [s, { dockerfile: `deploy/medias/${s}/Dockerfile`, contexte: `deploy/medias/${s}`, chemins: [`deploy/medias/${s}/**`] }])),
  keycloak: { dockerfile: 'deploy/socle/keycloak/Dockerfile', chemins: ['deploy/socle/keycloak/**', 'web/socle/vendor/plbls-ui/tokens.min.css'] },
  web: { dockerfile: 'web/plbls/plateforme/Dockerfile', contexte: 'web/plbls', preparation: 'web/plbls/plateforme/preparer.sh', natifs: 'estompe' },
}

export const PLATEFORMES = ['android', 'windows', 'linux', 'macos']

const APPS = {
  estompe: {
    composant: 'estompe-app',
    cle: 'ANDROID',
    verifie: ['apps/estompe/**', 'api/estompe/dictee/**', 'plbls.env'],
    chemins: ['Cargo.toml', ...NPM, 'tsconfig.base.json', 'plbls.env', 'packages/**', ...WEB, 'apps/estompe/**', 'scripts/estompe/**',
      'api/estompe/core/updates.json', 'api/estompe/dictee/**'],
  },
  virage: { composant: 'virage', cle: 'VIRAGE', verifie: ['apps/virage/**', 'plbls.env'], chemins: ['apps/virage/**', 'plbls.env'] },
  taniere: { composant: 'taniere-app', cle: 'TANIERE', verifie: ['apps/taniere/**', 'plbls.env'], chemins: ['apps/taniere/**', 'plbls.env'] },
}

export const COMPOSANTS = {
  ...Object.fromEntries([...SERVICES_RUST, ...MEDIAS, 'keycloak'].map((s) => [s, { version: s, images: [s] }])),
  ui: { version: 'ui', archives: 'packages/ui/scripts/archives.sh' },
  'estompe-api': { version: 'api', images: ['estompe', 'estompe-dictee'] },
  'estompe-app': { version: 'app', images: ['web'] },
  virage: { version: 'virage' },
  'taniere-app': { version: 'taniere-app' },
}

const PAQUETS = { security: 'auth-gateway' }
const TESTS_LOURDS = ['entracte', 'sablier']

const git = (...args) => execFileSync('git', args, { encoding: 'utf8', maxBuffer: 64 << 20 }).trim()
const specs = (chemins) => chemins.map((c) => (c.startsWith('!') ? `:(exclude,glob)${c.slice(1)}` : `:(glob)${c}`))

export function empreinte(chemins, version = '') {
  return createHash('sha256').update(`${version}\n${git('ls-files', '-s', '--', ...specs(chemins))}`).digest('hex').slice(0, 20)
}

const candidat = (chemins, version) => `candidat-${empreinte(chemins, version)}`

const versionsDe = (ref) => JSON.parse(ref ? git('show', `${ref}:.version`) : readFileSync('.version', 'utf8'))

export const composantsModifies = (base) => {
  const [avant, apres] = [versionsDe(base), versionsDe()]
  return Object.entries(COMPOSANTS).filter(([, c]) => apres[c.version] && apres[c.version] !== avant[c.version])
    .map(([nom, c]) => ({ nom, version: apres[c.version], images: c.images ?? [] }))
}

export const versionApp = (projet, ref) => versionsDe(ref)[COMPOSANTS[APPS[projet].composant].version]

export const candidatNatif = (mode, projet, plateforme) =>
  `${mode}-${projet}-${plateforme}-${empreinte([...APPS[projet].chemins, ...CI_NATIF, SANS_CADENCE], versionApp(projet))}`

function candidatLivre(projet, plateforme) {
  const fichier = `apps/${projet}/${plateforme}/ci/cadence.json`
  return existsSync(fichier) ? JSON.parse(readFileSync(fichier, 'utf8')).livree?.candidat : undefined
}

function natifs(mode, projets) {
  return projets.flatMap((projet) => PLATEFORMES.filter((p) => existsSync(`apps/${projet}/${p}/ci/${mode}.sh`)).map((plateforme) => {
    const { cle } = APPS[projet]
    const verrous = [`apps/${projet}/**/Cargo.lock`, `apps/${projet}/**/*.gradle*`, `apps/${projet}/**/gradle/**`]
    return {
      projet, plateforme, mode, cle, verrous: empreinte(verrous),
      candidat: (mode === 'construire' && candidatLivre(projet, plateforme)) || candidatNatif(mode, projet, plateforme),
    }
  }))
}

function descriptionImage(nom, version = '') {
  const { dockerfile, chemins, contexte = '.', preparation = '', natifs: projet } = IMAGES[nom]
  const apps = projet ? natifs('construire', [projet]).map((n) => n.candidat) : []
  return {
    nom, dockerfile, contexte, preparation, version, natifs: apps.join(' '),
    candidat: candidat([...(chemins ?? [...APPS[projet].chemins, SANS_CADENCE]), ...CI_IMAGE], apps.join(' ')),
  }
}

export function planPr(complet) {
  const touche = (...chemins) => complet || git('diff', '--name-only', 'HEAD^1', 'HEAD', '--', ...specs([...chemins, ...CI])) !== ''
  const cargo = [...CARGO, 'deny.toml']

  const services = SERVICES_RUST.filter((s) =>
    touche(`api/${s}/**`, 'api/commun/**', `docs/${s}/openapi.yaml`, ...cargo, ...(s === 'aegis' ? [] : [SANS_MD])))
  const api = touche('api/estompe/**', SANS_MD, 'deploy/applis/.env.example', 'docs/estompe/openapi.yaml', 'scripts/estompe/paquets-cargo.sh', ...cargo, 'plbls.env')
  const catalogue = touche('docs/aegis/fonctionnalites.md')
  const paquets = (noms) => noms.map((s) => `-p ${PAQUETS[s] ?? s}`).join(' ')
  const legers = services.filter((s) => !TESTS_LOURDS.includes(s))
  const lourds = services.filter((s) => TESTS_LOURDS.includes(s))
  const tests = [
    ...(api || catalogue ? [{ nom: 'estompe', paquets: execFileSync('scripts/estompe/paquets-cargo.sh', { encoding: 'utf8' }).trim() }] : []),
    ...(services.length ? [{ nom: 'services', paquets: `-p commun ${paquets(legers)}`.trim() }] : []),
    ...(lourds.length ? [{ nom: 'entracte-sablier', paquets: paquets(lourds) }] : []),
  ]

  const npm = touche(...NPM, 'scripts/*', 'scripts/sentinelle/**', 'biome.json', 'tsconfig.base.json')
  const estompe = npm || touche(...WEB, 'packages/ui-svelte/**', 'apps/estompe/*/src/**', 'apps/estompe/*/src-tauri/tauri.conf.json', 'plbls.env',
    'apps/estompe/crates/core/ts/**', 'scripts/estompe/*.mjs', 'api/estompe/core/src/catalogue.rs', SANS_MD)
  const espaces = [
    [touche('packages/ui/**', SANS_MD), 'packages/ui'],
    [touche('packages/ui-svelte/**', 'packages/ui/src/scss/**', SANS_MD), 'packages/ui-svelte'],
    [false, 'packages/deepmerge'],
    [estompe, 'web/plbls'],
    [touche('web/vigie/**', 'packages/ui/**', 'packages/ui-svelte/**', SANS_MD), 'web/vigie'],
    [estompe || touche('web/taniere/**', 'packages/ui/**', SANS_MD), 'web/taniere'],
  ].filter(([oui]) => npm || oui).map(([, espace]) => espace)
  const lint = touche('**/*.scss', '**/*.html', '**/*.js', '**/*.mjs', '**/*.cjs', '**/*.ts', '**/*.svelte', '**/*.css', '**/*.json', '**/*.sh', '**/*.py', '**/*.md',
    '.nvmrc', '.shellcheckrc', 'biome.json', 'ruff.toml', 'justfile', 'scripts/**', 'deploy/**')

  const modifies = complet ? [] : git('diff', '--name-only', 'HEAD^1', 'HEAD').split('\n')
  const images = complet ? [] : Object.keys(IMAGES).filter((nom) => !IMAGES[nom].natifs)
    .filter((nom) => modifies.some((f) => [IMAGES[nom].dockerfile, `${IMAGES[nom].dockerfile}.dockerignore`, ...CI_IMAGE].includes(f)))
    .map((nom) => descriptionImage(nom))

  return {
    rust: touche(...cargo, '**/Dockerfile', 'api/**', SANS_MD),
    tests, espaces, lint, images,
    front: lint || espaces.length > 0,
    e2e: api || estompe,
    e2e_sections: estompe,
    e2e_vigie: espaces.includes('web/vigie'),
    e2e_taniere: espaces.includes('web/taniere'),
    natif: natifs('verifier', Object.keys(APPS).filter((p) => touche(...APPS[p].verifie, SANS_MD, ...CI_NATIF))),
  }
}

export function planLivraison(publier) {
  const versions = versionsDe()
  const tags = new Set(git('tag', '--list').split('\n'))
  const ici = publier ? new Set(git('tag', '--points-at', 'HEAD').split('\n')) : new Set()
  const noms = Object.keys(COMPOSANTS).filter((c) => {
    const version = versions[COMPOSANTS[c].version]
    const tag = `${c}-v${version}`
    return version && (!tags.has(tag) || ici.has(tag))
  })
  const projets = Object.keys(APPS).filter((p) => noms.includes(APPS[p].composant))
  const images = noms.flatMap((c) => (COMPOSANTS[c].images ?? []).map((nom) => descriptionImage(nom, publier ? versions[COMPOSANTS[c].version] : '')))
  const construits = natifs('construire', projets)
  return {
    images: images.filter((i) => !i.natifs),
    images_natives: images.filter((i) => i.natifs),
    natif: [...construits, ...natifs('essayer', projets)],
    fichiers: construits.map((n) => n.candidat).join(' '),
    archives: noms.map((c) => COMPOSANTS[c].archives).filter(Boolean).join(' '),
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [mode] = process.argv.slice(2)
  const plans = {
    pr: () => planPr(false),
    complet: () => planPr(true),
    preparer: () => planLivraison(false),
    publier: () => planLivraison(true),
  }
  if (!plans[mode]) throw new Error('usage : ci-plan.mjs pr|complet|preparer|publier')
  const plan = plans[mode]()
  if (process.env.GH_TOKEN && ['preparer', 'publier'].includes(mode)) plan.natif = plan.natif.filter((n) => !trouver(n.candidat))
  console.log(JSON.stringify(plan, null, 2))
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `plan=${JSON.stringify(plan)}\n`)
}
