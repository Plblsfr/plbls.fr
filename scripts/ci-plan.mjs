import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { appendFileSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { SERVICES_RUST } from './estompe/version.mjs'

const CARGO = ['Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml']
const NPM = ['package.json', 'package-lock.json', '.nvmrc', 'packages/deepmerge/**']
const SANS_MD = '!**/*.md'
const CI = ['.github/workflows/ci.yml', 'scripts/ci-plan.mjs']
const CI_IMAGE = ['.github/workflows/_image.yml', 'scripts/ci-essai-image.sh']

const imageRust = (dossier, plus = []) => ({
  dockerfile: `${dossier}/Dockerfile`,
  chemins: [...CARGO, '.dockerignore', 'plbls.env', 'api/commun/**', `${dossier}/**`, ...plus],
})

export const IMAGES = {
  ...Object.fromEntries(SERVICES_RUST.map((s) => [s, imageRust(`api/${s}`)])),
  vigie: imageRust('api/vigie', [...NPM, 'tsconfig.base.json', 'packages/**', 'web/vigie/**']),
  estompe: imageRust('api/estompe'),
  'estompe-dictee': imageRust('api/estompe/dictee'),
  'plbls-ui': { dockerfile: 'packages/ui/Dockerfile', chemins: [...NPM, 'packages/ui/**', 'web/estompe/package.json'] },
}

const COMPOSANTS = {
  ...Object.fromEntries(SERVICES_RUST.map((s) => [s, { version: s, images: [s] }])),
  ui: { version: 'ui', images: ['plbls-ui'] },
  'estompe-api': { version: 'api', images: ['estompe', 'estompe-dictee'] },
  'estompe-app': {
    version: 'app',
    app: ['Cargo.toml', ...NPM, 'tsconfig.base.json', 'plbls.env', 'packages/**', 'web/estompe/**', 'apps/estompe/**', 'scripts/estompe/**',
      'api/estompe/core/updates.json', 'api/estompe/dictee/**', '.github/workflows/_app.yml'],
  },
  virage: { version: 'virage', virage: ['plbls.env', 'apps/virage/**', '.github/workflows/_virage.yml'] },
}

const PAQUETS = { security: 'auth-gateway' }
const TESTS_LOURDS = ['entracte', 'sablier']

const git = (...args) => execFileSync('git', args, { encoding: 'utf8', maxBuffer: 64 << 20 }).trim()
const specs = (chemins) => chemins.map((c) => (c.startsWith('!') ? `:(exclude,glob)${c.slice(1)}` : `:(glob)${c}`))

export function empreinte(chemins, version = '') {
  return createHash('sha256').update(`${version}\n${git('ls-files', '-s', '--', ...specs(chemins))}`).digest('hex').slice(0, 20)
}

const candidat = (chemins, version) => `candidat-${empreinte(chemins, version)}`

const descriptionImage = (nom) => ({ nom, dockerfile: IMAGES[nom].dockerfile, candidat: candidat([...IMAGES[nom].chemins, ...CI_IMAGE]) })

export function planPr(complet) {
  const touche = (...chemins) => complet || git('diff', '--name-only', 'HEAD^1', 'HEAD', '--', ...specs([...chemins, ...CI])) !== ''
  const cargo = [...CARGO, 'deny.toml']

  const services = SERVICES_RUST.filter((s) =>
    touche(`api/${s}/**`, 'api/commun/**', `docs/${s}/openapi.yaml`, ...cargo, ...(s === 'aegis' ? [] : [SANS_MD])))
  const api = touche('api/estompe/**', SANS_MD, 'deploy/estompe/.env.example', 'docs/estompe/openapi.yaml', 'scripts/estompe/paquets-cargo.sh', ...cargo, 'plbls.env')
  const catalogue = touche('docs/aegis/fonctionnalites.md')
  const paquets = (noms) => noms.map((s) => `-p ${PAQUETS[s] ?? s}`).join(' ')
  const legers = services.filter((s) => !TESTS_LOURDS.includes(s))
  const lourds = services.filter((s) => TESTS_LOURDS.includes(s))
  const tests = [
    ...(api || catalogue ? [{ nom: 'estompe', paquets: execFileSync('scripts/estompe/paquets-cargo.sh', { encoding: 'utf8' }).trim() }] : []),
    ...(services.length ? [{ nom: 'services', paquets: `-p commun ${paquets(legers)}`.trim() }] : []),
    ...(lourds.length ? [{ nom: 'entracte-sablier', paquets: paquets(lourds) }] : []),
  ]

  const npm = touche(...NPM, 'scripts/*', 'biome.json', 'tsconfig.base.json')
  const estompe = npm || touche('web/estompe/**', 'packages/ui-svelte/**', 'apps/estompe/*/src/**', 'apps/estompe/*/src-tauri/tauri.conf.json', 'plbls.env',
    'apps/estompe/crates/core/ts/**', 'scripts/estompe/*.mjs', 'api/estompe/core/src/catalogue.rs', SANS_MD)
  const espaces = [
    [touche('packages/ui/**', SANS_MD), 'packages/ui'],
    [touche('packages/ui-svelte/**', SANS_MD), 'packages/ui-svelte'],
    [false, 'packages/deepmerge'],
    [estompe, 'web/estompe'],
    [touche('web/vigie/**', 'packages/ui/**', 'packages/ui-svelte/**', SANS_MD), 'web/vigie'],
  ].filter(([oui]) => npm || oui).map(([, espace]) => espace)
  const lint = touche('**/*.scss', '**/*.html', '**/*.js', '**/*.mjs', '**/*.cjs', '**/*.ts', '**/*.svelte', '**/*.css', '**/*.json', '**/*.sh', '**/*.py', '**/*.md',
    '.nvmrc', '.shellcheckrc', 'biome.json', 'ruff.toml', 'justfile', 'scripts/**', 'deploy/docker-compose.yml', 'deploy/**/.env.example')

  const modifies = complet ? [] : git('diff', '--name-only', 'HEAD^1', 'HEAD').split('\n')
  const images = complet ? [] : Object.keys(IMAGES)
    .filter((nom) => modifies.some((f) => [IMAGES[nom].dockerfile, `${IMAGES[nom].dockerfile}.dockerignore`, ...CI_IMAGE].includes(f)))
    .map(descriptionImage)

  return {
    changelog: !complet && touche('api/estompe/**', 'web/estompe/**', 'packages/ui-svelte/**', 'apps/estompe/**', 'docs/estompe/**', 'deploy/estompe/**', 'scripts/estompe/**', '.version', 'agents/**'),
    rust: touche(...cargo, '**/Dockerfile', 'api/**', SANS_MD),
    tests, espaces, lint, images,
    front: lint || espaces.length > 0,
    e2e: api || estompe,
    e2e_sections: estompe,
    e2e_vigie: espaces.includes('web/vigie'),
    tauri: touche('apps/estompe/**', 'api/estompe/dictee/**', 'scripts/estompe/tests-tauri.sh', SANS_MD, 'plbls.env'),
    virage: touche('apps/virage/android/**', 'plbls.env'),
  }
}

export function planLivraison(ref) {
  const versions = JSON.parse(readFileSync('.version', 'utf8'))
  let noms
  let version = ''
  if (ref.startsWith('refs/tags/')) {
    const tag = ref.slice('refs/tags/'.length)
    const [, composant, numero] = tag.match(/^(.+)-v(\d+\.\d+\.\d+)$/) ?? []
    if (!Object.hasOwn(COMPOSANTS, composant ?? '')) throw new Error(`tag ${tag} hors convention <composant>-vX.Y.Z`)
    if (versions[COMPOSANTS[composant].version] !== numero) throw new Error(`tag ${tag}, version ${versions[COMPOSANTS[composant].version]} dans .version`)
    noms = [composant]
    version = numero
  } else {
    const tags = new Set(git('tag', '--list').split('\n'))
    noms = Object.keys(COMPOSANTS).filter((c) => !tags.has(`${c}-v${versions[COMPOSANTS[c].version]}`))
  }
  const app = noms.map((c) => COMPOSANTS[c].app).find(Boolean)
  const virage = noms.map((c) => COMPOSANTS[c].virage).find(Boolean)
  return {
    version,
    composant: version ? noms[0] : '',
    images: noms.flatMap((c) => COMPOSANTS[c].images ?? []).map(descriptionImage),
    app: app ? candidat(app, versions.app) : '',
    virage: virage ? candidat(virage, versions.virage) : '',
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [mode] = process.argv.slice(2)
  const plans = {
    pr: () => planPr(false),
    complet: () => planPr(true),
    livraison: () => planLivraison(process.env.GITHUB_REF ?? ''),
  }
  if (!plans[mode]) throw new Error('usage : ci-plan.mjs pr|complet|livraison')
  const plan = plans[mode]()
  console.log(JSON.stringify(plan, null, 2))
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `plan=${JSON.stringify(plan)}\n`)
}
