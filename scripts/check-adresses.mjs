import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { lireEnv } from './estompe/tauri-adresses.mjs'

const racine = fileURLToPath(new URL('..', import.meta.url))
const COMMENTAIRE = /^\s*(#(?!\[)|\/\/|\/?\*|--|<!--)/

export const EXCEPTIONS = [
  { fichier: /^apps\/estompe\/(windows|android)\/src-tauri\/tauri\.conf\.json$/, ligne: /"csp"|updates\/latest\.json/, raison: 'écrites depuis plbls.env par tauri-adresses.mjs, vérifiées par un test' },
  { fichier: /^web\/plbls\/\.env\.example$/, ligne: /^VITE_/, raison: 'exemple de configuration du poste de dev' },
  { fichier: /^deploy\/applis\/\.env\.example$/, ligne: /^LIVEKIT_TURN_DOMAIN=/, raison: 'configuration : seul endroit de ce domaine, lu par Traefik et LiveKit' },
  { fichier: /^deploy\/applis\/livekit\.yml$/, ligne: /\/voice\/webhook$/, raison: 'configuration de LiveKit, qui ne lit pas plbls.env' },
  { fichier: /^deploy\/vps\/prive\.yaml$/, ligne: /^- url: /, raison: 'configuration de Traefik, qui ne lit pas plbls.env' },
  { fichier: /^deploy\/dev\/keycloak-realm\.json$/, ligne: /"(from|fromDisplayName|email)"/, raison: 'realm de dev' },
  { fichier: /^web\/plbls\/public\/(cgu|confidentialite|mentions-legales)\.html$/, ligne: /mailto:|\/tirelire\//, raison: 'contact et lien des textes légaux, à relire à la main' },
  { fichier: /^api\/security\/src\/routes\/(cles|otp)\.rs$/, ligne: /"(name|userLabel)": /, raison: 'nom affiché, pas une adresse' },
  { fichier: /^\.github\/workflows\/livraison\.yml$/, ligne: /git config user\.email/, raison: 'signature des commits de la CI' },
]

export const ignore = (f) => f === 'plbls.env' || /^(docs|changelog\.d)\/|\.md$|(^|\/)(vendor|e2e|bruno|tests?|androidTest)\/|\.(test|spec)\.\w+$|(^|\/)(tests?|testutil|tests_\w+)\.rs$|^scripts\/(security|python)\//.test(f)

export const horsTests = (texte) => texte.split(/^#\[cfg\(test\)\]\n(?:#\[.*\]\n)*(?:pub(?:\([^)]*\))? )?mod \w+ \{/m)[0]
const NOM = '"[A-Z][A-Z0-9]*_[A-Z0-9_]+"'
const VALEUR = '(?:"[^"]+"|[1-9])'
const SECOURS = new RegExp(`\\w\\(${NOM},\\s*"[^"]+"|${NOM}[^;{}]*?\\.unwrap_or(?:_else)?\\((?:\\|\\w*\\|\\s*)?${VALEUR}`, 'g')

export function valeursDeSecours(texte) {
  const code = horsTests(texte)
  return [...code.matchAll(SECOURS)].map((m) => ({ ligne: code.slice(0, m.index).split('\n').length, texte: m[0].replace(/\s+/g, ' ') }))
}

export function verifierSecours() {
  const fichiers = execFileSync('git', ['ls-files', '--cached', '--others', '--exclude-standard', 'api/**/*.rs'], { cwd: racine, encoding: 'utf8' }).trim().split('\n').filter((f) => !ignore(f) && existsSync(`${racine}/${f}`))
  return fichiers.flatMap((f) => valeursDeSecours(readFileSync(`${racine}/${f}`, 'utf8')).map((a) => `${f}:${a.ligne} : ${a.texte.slice(0, 160)}`))
}

export function adressesEnDur(texte, domaine, rust = false) {
  const d = domaine.replaceAll('.', '\\.')
  const motif = new RegExp(`[\\w*-]+\\.${d}(?![\\w-]|\\.\\w)|(?://|@)${d}(?![\\w-]|\\.\\w)|(['"\`])\\.?${d}\\1|(?:https?|wss?)://(?!localhost)[a-z][\\w-]*:\\d`)
  const code = rust ? horsTests(texte) : texte
  return code.split('\n').flatMap((ligne, i) => (!COMMENTAIRE.test(ligne) && motif.test(ligne) ? [{ ligne: i + 1, texte: ligne.trim() }] : []))
}

export function verifier(domaine = lireEnv().DOMAINE) {
  if (!domaine) throw new Error('DOMAINE absent de plbls.env')
  const fichiers = execFileSync('git', ['grep', '-IlE', '--untracked', '-e', domaine.replaceAll('.', '\\.'), '-e', '(https?|wss?)://[a-z][a-z0-9_-]*:[0-9]'], { cwd: racine, encoding: 'utf8' }).trim().split('\n').filter((f) => !ignore(f))
  return fichiers.flatMap((f) => adressesEnDur(readFileSync(`${racine}/${f}`, 'utf8'), domaine, f.endsWith('.rs'))
    .filter((a) => !EXCEPTIONS.some((e) => e.fichier.test(f) && e.ligne.test(a.texte)))
    .map((a) => `${f}:${a.ligne} : ${a.texte.slice(0, 160)}`))
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const trouvees = verifier()
  if (trouvees.length) {
    console.error(`Adresse écrite dans le code. La mettre dans plbls.env et la lire par sa variable (AGENTS.md, « Adresses ») :\n${trouvees.map((t) => `  ${t}`).join('\n')}`)
    process.exit(1)
  }
  const secours = verifierSecours()
  if (secours.length) {
    console.error(`Valeur de secours écrite dans le code. La mettre dans plbls.env et exiger la variable avec commun::env::requise ou nombre (AGENTS.md, « Adresses et réglages ») :\n${secours.map((t) => `  ${t}`).join('\n')}`)
    process.exit(1)
  }
  console.log('Adresses et valeurs de secours : aucune écrite dans le code')
}
