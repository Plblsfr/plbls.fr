import { app, BrowserWindow, desktopCapturer, dialog, ipcMain, Menu, nativeImage, net, protocol, safeStorage, screen, session, shell, Tray } from 'electron'
import { readFileSync, renameSync, writeFileSync } from 'node:fs'
import { chmod, mkdir, open, rename, rm, writeFile } from 'node:fs/promises'
import { execFile, spawn } from 'node:child_process'
import { once } from 'node:events'
import { createServer } from 'node:http'
import { homedir } from 'node:os'
import { join, normalize } from 'node:path'
import { pathToFileURL } from 'node:url'
import { promisify } from 'node:util'
import { cheminLibre, descriptionSources, empreinteSignee, nomPropre, verifierRequete, verifierSignature } from './coeur.mjs'

const ORIGINE = 'tauri://localhost'
const DELAI_CONNEXION = 5 * 60_000
const INTERVALLE = 250
const ici = import.meta.dirname
const reglages = JSON.parse(readFileSync(join(ici, 'reglages.json'), 'utf8'))
const icone = join(ici, 'icone.png')
const PARTAGE = join(ici, '../../plbls-partage')
const WAYLAND = process.env.XDG_SESSION_TYPE === 'wayland'
const DONNEES = process.env.XDG_DATA_HOME || join(homedir(), '.local/share')
const DOSSIER = join(DONNEES, 'plbls')
const PERMISSIONS = ['media', 'display-capture', 'notifications', 'fullscreen', 'clipboard-read', 'clipboard-sanitized-write', 'speaker-selection', 'screen-wake-lock', 'persistent-storage', 'pointerLock']

let fenetre
let barre
let quitter = false
let sources = []
let choisie
let partage

if (!app.requestSingleInstanceLock()) app.exit(0)
protocol.registerSchemesAsPrivileged([{ scheme: 'tauri', privileges: { standard: true, secure: true, supportFetchAPI: true, corsEnabled: true, stream: true, codeCache: true } }])
if (!/KDE/i.test(process.env.XDG_CURRENT_DESKTOP ?? '')) app.commandLine.appendSwitch('password-store', 'gnome-libsecret')

const envoyer = (nom, donnees) => fenetre?.webContents.send('evenement', nom, donnees)
const ouvrir = (url) => { if (['https:', 'mailto:', 'tel:'].includes(new URL(url).protocol)) return shell.openExternal(url) }

function montrer() {
  if (fenetre.isMinimized()) fenetre.restore()
  fenetre.show()
  fenetre.focus()
}

const COFFRE = join(app.getPath('userData'), 'coffre.json')
const SANS_TROUSSEAU = 'v10'
const memoire = new Map()

function lireCoffre() {
  try { return JSON.parse(readFileSync(COFFRE, 'utf8')) } catch { return {} }
}

function ecrireCoffre(contenu) {
  writeFileSync(`${COFFRE}.partiel`, JSON.stringify(contenu), { mode: 0o600 })
  renameSync(`${COFFRE}.partiel`, COFFRE)
}

let attente

function ecouterConnexion() {
  attente?.serveur.close()
  const serveur = createServer()
  const reponse = new Promise((ok, ko) => {
    const delai = setTimeout(() => ko(new Error('délai de connexion dépassé')), DELAI_CONNEXION)
    serveur.on('close', () => { clearTimeout(delai); ko(new Error('connexion remplacée')) })
    serveur.on('request', (req, res) => {
      const recu = req.method === 'GET' && req.url.startsWith('/callback?')
      res.writeHead(recu ? 200 : 404, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store', connection: 'close' })
      res.end(`<!doctype html><meta charset=utf-8><title>Plbls</title><body style="font-family:system-ui;margin:3rem">${recu ? 'Connexion réussie. Tu peux fermer cet onglet et revenir à Plbls.' : 'Introuvable.'}</body>`)
      if (recu) ok(req.url.slice('/callback?'.length))
    })
  })
  reponse.catch(() => {}).finally(() => serveur.close())
  attente = { serveur, reponse }
  return new Promise((ok, ko) => serveur.once('error', ko).listen(0, '127.0.0.1', () => ok(serveur.address().port)))
}

const telechargements = new Map()
let suivant = 0

async function telecharger(url, chemin, { signal, avancer, lire }) {
  const r = await net.fetch(url, { signal, cache: 'no-store', credentials: 'omit' })
  if (!r.ok) throw new Error(`le serveur répond ${r.status}`)
  const total = Number(r.headers.get('content-length')) || null
  let recu = 0
  let dernier = 0
  avancer(0, total)
  try {
    const f = await open(chemin, 'w')
    try {
      for await (const morceau of r.body) {
        await f.writeFile(morceau)
        lire?.(morceau)
        recu += morceau.length
        if (Date.now() - dernier >= INTERVALLE) { avancer(recu, total); dernier = Date.now() }
      }
      await f.sync()
    } finally { await f.close() }
  } catch (e) {
    await rm(chemin, { force: true })
    throw e
  }
  avancer(recu, total ?? recu)
}

async function reserver(id, enregistrer) {
  const t = telechargements.get(id)
  if (!t || t.commence) throw new Error('destination inconnue')
  t.commence = true
  const partiel = `${t.chemin}.partiel`
  try {
    await enregistrer(partiel, t)
    await rename(partiel, t.chemin)
  } finally {
    telechargements.delete(id)
    await rm(partiel, { force: true })
  }
}

async function installerMiseAJour() {
  const r = await net.fetch(`${reglages.misesAJour}/linux.json`, { cache: 'no-store' })
  if (!r.ok) throw new Error(`linux.json : HTTP ${r.status}`)
  const { version, signature } = await r.json()
  const reception = join(DOSSIER, 'maj')
  await rm(reception, { recursive: true, force: true })
  await mkdir(reception, { recursive: true })
  const recue = join(reception, 'Plbls.AppImage')
  const empreinte = empreinteSignee()
  try {
    await telecharger(`${reglages.misesAJour}/Plbls.AppImage?v=${encodeURIComponent(version)}`, recue, {
      avancer: (recu, total) => envoyer('maj', total ? recu / total : 0),
      lire: (morceau) => empreinte.update(morceau),
    })
    if (!verifierSignature(empreinte.digest(), signature, reglages.clePublique)) throw new Error('signature de la mise à jour invalide')
    await chmod(recue, 0o755)
    await promisify(execFile)(recue, ['--installer'], { env: { ...process.env, APPIMAGE_EXTRACT_AND_RUN: '1', TMPDIR: reception } })
  } finally { await rm(reception, { recursive: true, force: true }) }
  relancer()
}

function relancer() {
  app.relaunch({ execPath: join(DOSSIER, 'app/AppRun'), args: [] })
  quitter = true
  app.quit()
}

async function desinstaller() {
  const { response } = await dialog.showMessageBox({ type: 'question', message: 'Désinstaller Plbls de cet ordinateur ?', buttons: ['Annuler', 'Désinstaller'], defaultId: 0, cancelId: 0 })
  if (response === 1) {
    for (const chemin of [DOSSIER, join(DONNEES, 'applications/plbls.desktop'), join(DONNEES, 'applications/plbls-partage.desktop'), join(DONNEES, 'icons/hicolor/256x256/apps/plbls.png')]) await rm(chemin, { recursive: true, force: true })
    app.quit()
  }
  return response === 1
}

const interrogerKwin = async (args, encoding) => (await promisify(execFile)(PARTAGE, args, { encoding, maxBuffer: Infinity })).stdout

function arreterPartage() {
  partage?.stdin.end()
  partage = undefined
}

async function partagerParKwin(demande) {
  arreterPartage()
  const p = spawn(PARTAGE, ['publier'])
  partage = p
  let erreur = ''
  p.stdin.on('error', () => {})
  p.stderr.on('data', (texte) => { erreur += texte })
  p.stdin.write(`${JSON.stringify(demande)}\n`)
  const [recu] = await Promise.race([once(p.stdout, 'data'), once(p, 'close').then(() => [])])
  if (!recu) throw new Error(erreur.trim() || 'partage arrêté')
  p.on('close', () => {
    if (partage !== p) return
    partage = undefined
    envoyer('partage-natif-fin')
  })
  return String(recu).trim()
}

const commandes = {
  'plugin:opener|open_url': ({ url }) => ouvrir(url),
  oauth_start: ecouterConnexion,
  async oauth_wait() {
    if (!attente) throw new Error('connexion non démarrée')
    const reponse = await attente.reponse
    montrer()
    return reponse
  },
  async native_fetch({ method, url, headers, body }) {
    verifierRequete({ methode: method, url, enTetes: headers }, reglages)
    const r = await net.fetch(url, { method, headers: Object.fromEntries(headers), body: body ?? undefined, cache: 'no-store', credentials: 'omit' })
    return { status: r.status, body: await r.text() }
  },
  async secret_get({ key }) {
    if (memoire.has(key)) return memoire.get(key)
    const chiffre = lireCoffre()[key]
    if (!chiffre) return null
    try { return (await safeStorage.decryptStringAsync(Buffer.from(chiffre, 'base64'))).result } catch { return null }
  },
  async secret_set({ key, value }) {
    memoire.set(key, value)
    const chiffre = await safeStorage.encryptStringAsync(value)
    if (chiffre.toString('latin1', 0, 3) !== SANS_TROUSSEAU && memoire.get(key) === value) ecrireCoffre({ ...lireCoffre(), [key]: chiffre.toString('base64') })
  },
  secret_delete({ key }) {
    memoire.delete(key)
    const { [key]: _, ...reste } = lireCoffre()
    ecrireCoffre(reste)
  },
  telechargement_destination({ nom }) {
    const id = `t${++suivant}`
    const chemin = cheminLibre(app.getPath('downloads'), nomPropre(nom), [...telechargements.values()].map((t) => t.chemin))
    telechargements.set(id, { chemin, arret: new AbortController() })
    return { id, chemin }
  },
  telechargement_ecrire: (octets, { headers }) => reserver(headers['x-telechargement'], (partiel) => writeFile(partiel, octets)),
  telechargement_lancer({ id, url }) {
    if (!['https:', 'http:'].includes(new URL(url).protocol)) throw new Error('adresse non autorisée')
    return reserver(id, (partiel, { arret }) => telecharger(url, partiel, { signal: arret.signal, avancer: (recu, total) => envoyer('telechargement', { id, recu, total }) }))
  },
  telechargement_annuler({ id }) {
    const t = telechargements.get(id)
    t?.arret.abort()
    if (!t?.commence) telechargements.delete(id)
  },
  maj_installer: installerMiseAJour,
  montrer,
  fenetre_maximisee: () => fenetre.isMaximized(),
  fenetre_reduire: () => fenetre.minimize(),
  fenetre_agrandir: () => (fenetre.isMaximized() ? fenetre.unmaximize() : fenetre.maximize()),
  fenetre_fermer: () => fenetre.close(),
  screen_native_start: partagerParKwin,
  screen_native_stop: arreterPartage,
  async capture_sources() {
    if (WAYLAND) return JSON.parse(await interrogerKwin(['sources', String(process.pid)], 'utf8'))
    const miniature = { width: 320, height: 180 }
    const plbls = fenetre.getMediaSourceId().split(':')[1]
    const [ecrans, fenetres] = await Promise.all(['screen', 'window'].map((type) => desktopCapturer.getSources({ types: [type], thumbnailSize: miniature })))
    sources = [...ecrans, ...fenetres.filter((s) => s.id.split(':')[1] !== plbls)]
    return descriptionSources(sources, screen.getAllDisplays(), screen.getPrimaryDisplay().id)
  },
  capture_miniature: async ({ id }) => (WAYLAND ? `data:image/jpeg;base64,${(await interrogerKwin(['apercu', id], 'buffer')).toString('base64')}` : sources.find((s) => s.id === id)?.thumbnail.toDataURL() ?? ''),
  capture_choisir({ id }) {
    if (!sources.some((s) => s.id === id)) throw new Error('source inconnue')
    choisie = id
  },
  pastille: ({ n }) => { app.setBadgeCount(n) },
}

ipcMain.handle('commande', async (e, nom, args, options) => {
  if (e.senderFrame?.origin !== ORIGINE || !Object.hasOwn(commandes, nom)) return { erreur: `commande refusée : ${nom}` }
  try { return { resultat: await commandes[nom](args ?? {}, options ?? {}) } } catch (err) { return { erreur: err instanceof Error ? err.message : String(err) } }
})

async function servir(requete) {
  const { pathname } = new URL(requete.url)
  const racine = join(ici, 'web')
  const chemin = normalize(join(racine, decodeURIComponent(pathname === '/' ? '/index.html' : pathname)))
  if (!chemin.startsWith(`${racine}/`)) return new Response(null, { status: 403 })
  try {
    const r = await net.fetch(pathToFileURL(chemin).href)
    const enTetes = new Headers(r.headers)
    enTetes.set('content-security-policy', reglages.csp)
    return new Response(r.body, { status: r.status, headers: enTetes })
  } catch {
    return new Response(null, { status: 404 })
  }
}

async function partagerEcran(_, rendre) {
  const [video] = WAYLAND ? await desktopCapturer.getSources({ types: ['screen', 'window'] }).catch(() => []) : [sources.find((s) => s.id === choisie)]
  choisie = undefined
  rendre(video ? { video } : null)
}

function menuContextuel(_, p) {
  const actions = p.isEditable ? ['undo', 'redo', 'cut', 'copy', 'paste', 'selectAll'] : p.selectionText ? ['copy'] : []
  const noms = { undo: 'Annuler', redo: 'Rétablir', cut: 'Couper', copy: 'Copier', paste: 'Coller', selectAll: 'Tout sélectionner' }
  if (actions.length) Menu.buildFromTemplate(actions.map((role) => ({ role, label: noms[role] }))).popup({ window: fenetre })
}

function creerFenetre() {
  fenetre = new BrowserWindow({ title: 'Plbls', width: 1100, height: 720, minWidth: 420, minHeight: 560, icon: icone, frame: false, webPreferences: { preload: join(ici, 'preload.cjs') } })
  const { webContents } = fenetre
  webContents.setWindowOpenHandler(({ url }) => { void ouvrir(url); return { action: 'deny' } })
  webContents.on('will-navigate', (e) => { if (!e.url.startsWith(`${ORIGINE}/`)) { e.preventDefault(); void ouvrir(e.url) } })
  webContents.on('context-menu', menuContextuel)
  fenetre.on('maximize', () => envoyer('maximisee', true))
  fenetre.on('unmaximize', () => envoyer('maximisee', false))
  fenetre.on('close', (e) => { if (!quitter) { e.preventDefault(); fenetre.hide() } })
  void fenetre.loadURL(`${ORIGINE}/`)
}

app.on('second-instance', (_, args) => {
  if (args.includes('--desinstaller')) void desinstaller()
  else if (args.includes('--installe')) relancer()
  else montrer()
})
app.on('before-quit', () => { quitter = true })

void app.whenReady().then(async () => {
  if (process.argv.includes('--desinstaller') && await desinstaller()) return
  protocol.handle('tauri', servir)
  const permise = (permission, origine) => PERMISSIONS.includes(permission) && (permission === 'fullscreen' || origine.startsWith(ORIGINE))
  session.defaultSession.setSpellCheckerEnabled(false)
  session.defaultSession.setPermissionCheckHandler((_, permission, origine) => permise(permission, origine))
  session.defaultSession.setPermissionRequestHandler((_, permission, rendre, { requestingUrl }) => rendre(permise(permission, requestingUrl)))
  session.defaultSession.setDisplayMediaRequestHandler(partagerEcran)
  Menu.setApplicationMenu(Menu.buildFromTemplate([{ label: 'Plbls', submenu: [
    { role: 'reload', label: 'Recharger' }, { role: 'togglefullscreen', label: 'Plein écran' },
    { role: 'zoomIn', label: 'Agrandir' }, { role: 'zoomOut', label: 'Réduire' }, { role: 'resetZoom', label: 'Taille normale' },
    { type: 'separator' }, { role: 'quit', label: 'Quitter', accelerator: 'Ctrl+Q' },
  ] }]))
  barre = new Tray(nativeImage.createFromPath(icone).resize({ width: 32 }))
  barre.setToolTip('Plbls')
  barre.setContextMenu(Menu.buildFromTemplate([{ label: 'Ouvrir Plbls', click: montrer }, { label: 'Quitter', click: () => app.quit() }]))
  barre.on('click', montrer)
  creerFenetre()
})
