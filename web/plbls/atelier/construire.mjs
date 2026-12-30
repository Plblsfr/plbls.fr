import { createHash } from 'node:crypto'
import { cpSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join, relative, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { hash } from '../../../node_modules/svelte/src/utils.js'

const ICI = fileURLToPath(new URL('.', import.meta.url))
const RACINE = resolve(ICI, '../../..')
const DOSSIERS_SVELTE = ['web/plbls/src', 'web/plbls/plateforme/src', 'web/socle', 'web/apps', 'apps/estompe/windows/src', 'packages/ui-svelte/src']
const INUTILES = ['mediapipe', 'config.js', 'sw.js', 'push-sw.js', 'manifest.webmanifest', 'apple-touch-icon.png', 'cgu.html', 'confidentialite.html', 'mentions-legales.html']
const LOURDS = /^(df_bg-|rnnoise|vision_wasm|workbox-).*|-(vietnamese|cyrillic|greek)[^/]*\.woff2$|\.wasm$/

const importmap = (dossier, base) => {
  const vocal = readdirSync(join(dossier, 'assets')).find((f) => /^livekit-client.*\.js$/.test(f))
  if (!vocal) throw new Error(`Atelier : livekit-client introuvable dans ${dossier}/assets`)
  return JSON.stringify({ imports: { [`${base}assets/${vocal}`]: '/atelier/copie/faux-livekit.js' } })
}

export function pageDeLaCopie(html, carte, scripts) {
  if (!html.includes('<script type="module"')) throw new Error('Atelier : la page du build n’a plus de script de module')
  return html
    .replace(/<script src="[^"]*config\.js"><\/script>/, '')
    .replace(/<link rel="manifest"[^>]*>/, '')
    .replace(/<script id="vite-plugin-pwa[^>]*><\/script>/, '')
    .replace('<script type="module"', `<script type="importmap">${carte}</script>\n    ${scripts.map((s) => `<script src="/atelier/copie/${s}"></script>`).join('\n    ')}\n    <script type="module"`)
}

export function sourcesDesClasses(css, fichiers) {
  const presentes = new Set(css.match(/svelte-[a-z0-9]+/g) ?? [])
  const sources = {}
  for (const f of fichiers) {
    for (const nom of [f, relative('web/plbls', f), join(RACINE, f)]) {
      const classe = `svelte-${hash(nom)}`
      if (presentes.has(classe)) sources[classe] = f
    }
  }
  return sources
}

const lireCss = (dossier) => readdirSync(join(dossier, 'assets')).filter((f) => f.endsWith('.css')).map((f) => readFileSync(join(dossier, 'assets', f), 'utf8')).join('\n')

export async function construireAtelier(dist) {
  const sortie = join(dist, 'atelier')
  const windows = join(sortie, 'windows')
  rmSync(sortie, { recursive: true, force: true })
  const { build } = await import('vite')
  await build({ configFile: join(ICI, '../vite.config.ts'), root: join(ICI, '..'), mode: 'windows', base: '/atelier/windows/', logLevel: 'warn', build: { outDir: windows, emptyOutDir: true } })
  for (const f of INUTILES) rmSync(join(windows, f), { recursive: true, force: true })
  for (const f of readdirSync(join(windows, 'assets'))) if (LOURDS.test(f)) rmSync(join(windows, 'assets', f))
  for (const f of readdirSync(windows)) if (f.startsWith('workbox-')) rmSync(join(windows, f))

  cpSync(ICI, sortie, { recursive: true, filter: (f) => !/construire\.mjs$|\.test\.ts$|\.md$/.test(f) })
  for (const [police, nom] of [['bricolage-grotesque', 'titres'], ['instrument-sans', 'texte']]) {
    cpSync(join(RACINE, `node_modules/@fontsource-variable/${police}/files/${police}-latin-wght-normal.woff2`), join(sortie, `${nom}.woff2`))
  }

  const cartes = [importmap(dist, '/'), importmap(windows, '/atelier/windows/')]
  writeFileSync(join(sortie, 'web.html'), pageDeLaCopie(readFileSync(join(dist, 'index.html'), 'utf8'), cartes[0], ['copie.js', 'vivant.js']))
  writeFileSync(join(windows, 'index.html'), pageDeLaCopie(readFileSync(join(windows, 'index.html'), 'utf8'), cartes[1], ['copie.js', 'vivant.js', 'tauri.js']))
  writeFileSync(join(sortie, 'empreintes.csp'), cartes.map((c) => `'sha256-${createHash('sha256').update(c).digest('base64')}'`).join(' '))

  const fichiers = DOSSIERS_SVELTE.flatMap((d) => readdirSync(join(RACINE, d), { recursive: true }).filter((f) => f.endsWith('.svelte')).map((f) => `${d}/${f}`))
  const sources = sourcesDesClasses(lireCss(dist) + lireCss(windows), fichiers)
  if (Object.keys(sources).length < 100) throw new Error('Atelier : les classes de Svelte ne correspondent plus aux fichiers')
  writeFileSync(join(sortie, 'sources.js'), `export const SOURCES = ${JSON.stringify(sources)}\n`)
}
