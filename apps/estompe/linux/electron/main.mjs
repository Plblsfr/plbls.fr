import { app, BrowserWindow, desktopCapturer, ipcMain, Menu, nativeImage, net, protocol, safeStorage, session, shell, Tray } from 'electron'
import { mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { chmod, open, rename, rm, writeFile } from 'node:fs/promises'
import { createServer } from 'node:http'
import { homedir } from 'node:os'
import { join, normalize } from 'node:path'
import { pathToFileURL } from 'node:url'
import { cheminLibre, empreinteSignee, nomPropre, verifierRequete, verifierSignature } from './coeur.mjs'

const ORIGINE = 'tauri://localhost'
const DELAI_CONNEXION = 5 * 60_000
const INTERVALLE = 250
const ici = import.meta.dirname
const reglages = JSON.parse(readFileSync(join(ici, 'reglages.json'), 'utf8'))
const icone = join(ici, 'icone.png')
const PERMISSIONS = ['media', 'display-capture', 'notifications', 'fullscreen', 'clipboard-read', 'clipboard-sanitized-write', 'speaker-selection', 'screen-wake-lock', 'persistent-storage', 'pointerLock']

let fenetre
let barre
let quitter = false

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
  const cible = process.env.APPIMAGE
  if (!cible) throw new Error('mise à jour possible seulement depuis le fichier Plbls.AppImage')
  const r = await net.fetch(`${reglages.misesAJour}/linux.json`, { cache: 'no-store' })
  if (!r.ok) throw new Error(`linux.json : HTTP ${r.status}`)
  const { version, signature } = await r.json()
  const partiel = `${cible}.partiel`
  const empreinte = empreinteSignee()
  try {
    await telecharger(`${reglages.misesAJour}/Plbls.AppImage?v=${encodeURIComponent(version)}`, partiel, {
      avancer: (recu, total) => envoyer('maj', total ? recu / total : 0),
      lire: (morceau) => empreinte.update(morceau),
    })
    if (!verifierSignature(empreinte.digest(), signature, reglages.clePublique)) throw new Error('signature de la mise à jour invalide')
    await chmod(partiel, 0o755)
    await rename(partiel, cible)
  } catch (e) {
    await rm(partiel, { force: true })
    throw e.code === 'EACCES' || e.code === 'EROFS' ? new Error(`impossible d’écrire dans le dossier de ${cible}`) : e
  }
  quitter = true
  app.relaunch({ execPath: cible, args: [] })
  app.quit()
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

async function choisirEcran(_, rendre) {
  const sources = await desktopCapturer.getSources({ types: ['screen', 'window'], thumbnailSize: { width: 160, height: 90 } }).catch(() => [])
  if (process.env.XDG_SESSION_TYPE === 'wayland' || sources.length < 2) return rendre(sources[0] ? { video: sources[0] } : null)
  let choix = null
  const menu = Menu.buildFromTemplate(sources.map((s) => ({ label: s.name.replaceAll('&', '&&'), icon: s.thumbnail.isEmpty() ? undefined : s.thumbnail, click: () => { choix = s } })))
  menu.popup({ window: fenetre, callback: () => setImmediate(() => rendre(choix ? { video: choix } : null)) })
}

function menuContextuel(_, p) {
  const actions = p.isEditable ? ['undo', 'redo', 'cut', 'copy', 'paste', 'selectAll'] : p.selectionText ? ['copy'] : []
  const noms = { undo: 'Annuler', redo: 'Rétablir', cut: 'Couper', copy: 'Copier', paste: 'Coller', selectAll: 'Tout sélectionner' }
  if (actions.length) Menu.buildFromTemplate(actions.map((role) => ({ role, label: noms[role] }))).popup({ window: fenetre })
}

function creerFenetre() {
  fenetre = new BrowserWindow({ title: 'Plbls', width: 1100, height: 720, minWidth: 420, minHeight: 560, icon: icone, autoHideMenuBar: true, webPreferences: { preload: join(ici, 'preload.cjs') } })
  const { webContents } = fenetre
  webContents.setWindowOpenHandler(({ url }) => { void ouvrir(url); return { action: 'deny' } })
  webContents.on('will-navigate', (e) => { if (!e.url.startsWith(`${ORIGINE}/`)) { e.preventDefault(); void ouvrir(e.url) } })
  webContents.on('context-menu', menuContextuel)
  fenetre.on('close', (e) => { if (!quitter) { e.preventDefault(); fenetre.hide() } })
  void fenetre.loadURL(`${ORIGINE}/`)
}

function ajouterAuMenu() {
  if (!process.env.APPIMAGE) return
  const donnees = process.env.XDG_DATA_HOME || join(homedir(), '.local/share')
  const commande = `"${process.env.APPIMAGE.replace(/["`$\\]/g, '\\$&').replaceAll('%', '%%')}"`
  const lanceur = readFileSync(join(ici, 'plbls.desktop'), 'utf8').replace(/^Exec=.*$/m, () => `Exec=${commande}`)
  for (const [dossier, fichier, contenu] of [['icons/hicolor/256x256/apps', 'plbls.png', readFileSync(icone)], ['applications', 'plbls.desktop', lanceur]]) {
    mkdirSync(join(donnees, dossier), { recursive: true })
    writeFileSync(join(donnees, dossier, fichier), contenu)
  }
}

app.on('second-instance', () => montrer())
app.on('before-quit', () => { quitter = true })

void app.whenReady().then(() => {
  protocol.handle('tauri', servir)
  const permise = (permission, origine) => PERMISSIONS.includes(permission) && (permission === 'fullscreen' || origine.startsWith(ORIGINE))
  session.defaultSession.setSpellCheckerEnabled(false)
  session.defaultSession.setPermissionCheckHandler((_, permission, origine) => permise(permission, origine))
  session.defaultSession.setPermissionRequestHandler((_, permission, rendre, { requestingUrl }) => rendre(permise(permission, requestingUrl)))
  session.defaultSession.setDisplayMediaRequestHandler(choisirEcran)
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
  try { ajouterAuMenu() } catch (e) { console.warn('ajout au menu des applications impossible', e) }
})
