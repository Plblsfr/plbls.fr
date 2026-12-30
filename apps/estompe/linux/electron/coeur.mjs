import { createPublicKey, verify } from 'node:crypto'
import { existsSync } from 'node:fs'
import { join, parse } from 'node:path'
import { blake2b } from '@noble/hashes/blake2.js'

const EN_TETES = ['authorization', 'content-type', 'accept']
const CLE_ED25519 = Buffer.from('302a300506032b6570032100', 'hex')

export function verifierRequete({ methode, url, enTetes }, { keycloak, gateway, web }) {
  const u = new URL(url)
  const permises = [[keycloak, null], [gateway, '/'], [web, '/updates/']].map(([base, suite]) => {
    const b = new URL(base)
    return { hote: b.host, chemin: suite === null ? '/' : b.pathname.replace(/\/$/, '') + suite }
  })
  if (u.protocol !== 'https:' || !permises.some((p) => u.host === p.hote && u.pathname.startsWith(p.chemin))) throw new Error('adresse non autorisée')
  if (!['GET', 'POST'].includes(methode)) throw new Error('méthode non autorisée')
  if (enTetes.some(([nom]) => !EN_TETES.includes(nom.toLowerCase()))) throw new Error('en-tête non autorisé')
}

export function nomPropre(nom) {
  const propre = nom.replace(/[\\/:*?"<>|\p{Cc}]/gu, '_').trim().replace(/^[. ]+|[. ]+$/g, '')
  const { name, ext } = parse(propre)
  return [...name].slice(0, 100).join('') + ext.slice(0, 20) || 'fichier'
}

export function cheminLibre(dossier, nom, reserves = []) {
  const { name, ext } = parse(nom)
  for (let n = 0; ; n++) {
    const chemin = join(dossier, n ? `${name} (${n})${ext}` : nom)
    if (!existsSync(chemin) && !reserves.includes(chemin)) return chemin
  }
}

export function descriptionSources(sources, ecrans, principal) {
  return sources.map(({ id, name, display_id }) => {
    if (!id.startsWith('screen:')) return { id, kind: 'window', title: name, app: '', width: 0, height: 0 }
    const i = ecrans.findIndex((e) => String(e.id) === display_id)
    const { size, scaleFactor } = ecrans[i] ?? { size: { width: 0, height: 0 }, scaleFactor: 1 }
    const titre = ecrans[i] ? ecrans[i].label || `Écran ${i + 1}` : name
    return { id, kind: 'screen', title: ecrans[i]?.id === principal ? `${titre} (principal)` : titre, app: '', width: Math.round(size.width * scaleFactor), height: Math.round(size.height * scaleFactor) }
  })
}

const ligne = (texte, n) => Buffer.from(Buffer.from(texte, 'base64').toString().split('\n')[n] ?? '', 'base64')

export const empreinteSignee = () => blake2b.create({ dkLen: 64 })

export function verifierSignature(empreinte, signature, clePublique) {
  const cle = ligne(clePublique, 1)
  const s = ligne(signature, 1)
  if (cle.length !== 42 || s.length !== 74 || s.toString('latin1', 0, 2) !== 'ED' || !s.subarray(2, 10).equals(cle.subarray(2, 10))) return false
  return verify(null, empreinte, createPublicKey({ key: Buffer.concat([CLE_ED25519, cle.subarray(10)]), format: 'der', type: 'spki' }), s.subarray(10))
}
