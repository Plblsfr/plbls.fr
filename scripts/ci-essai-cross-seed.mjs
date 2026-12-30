import { createServer } from 'node:http'

const REPONSES = {
  '/api/v1/indexer': [{ id: 1, enable: false, protocol: 'torrent' }],
  '/api/v2/auth/login': 'Ok.',
  '/api/v2/app/version': 'v5.3.2',
  '/api/v2/app/preferences': {},
  '/api/v2/torrents/info': [],
}

createServer((requete, reponse) => {
  const contenu = REPONSES[new URL(requete.url, 'http://localhost').pathname]
  if (contenu === undefined) console.error(`inconnu : ${requete.url}`)
  reponse.writeHead(contenu === undefined ? 404 : 200, { 'set-cookie': 'SID=essai' })
  reponse.end(typeof contenu === 'string' ? contenu : JSON.stringify(contenu))
}).listen(9696)
