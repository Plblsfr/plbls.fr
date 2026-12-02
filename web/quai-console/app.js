const CLE_JETON = 'quai-console-jeton'
const contenu = document.getElementById('contenu')
const onglets = document.getElementById('onglets')

function lireJeton() {
  try { return sessionStorage.getItem(CLE_JETON) || '' } catch { return '' }
}

function garderJeton(j) {
  try { if (j) sessionStorage.setItem(CLE_JETON, j); else sessionStorage.removeItem(CLE_JETON) } catch {}
}

let jeton = lireJeton()

function h(balise, attributs = {}, ...enfants) {
  const e = document.createElement(balise)
  for (const [k, v] of Object.entries(attributs)) {
    if (v === undefined || v === null || v === false) continue
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v)
    else if (k === 'class') e.className = v
    else if (v === true) e.setAttribute(k, '')
    else e.setAttribute(k, String(v))
  }
  for (const c of enfants.flat()) {
    if (c === undefined || c === null || c === false) continue
    e.append(c instanceof Node ? c : document.createTextNode(String(c)))
  }
  return e
}

function notifier(message, erreur = false) {
  const n = h('div', { class: erreur ? 'erreur' : '' }, message)
  document.getElementById('notification').append(n)
  setTimeout(() => n.remove(), erreur ? 9000 : 4000)
}

class ErreurApi extends Error {
  constructor(statut, code, message) {
    super(message)
    this.statut = statut
    this.code = code
  }
}

async function api(methode, chemin, corps) {
  const options = { method: methode, headers: { Authorization: `Bearer ${jeton}` } }
  if (corps !== undefined) {
    options.headers['Content-Type'] = 'application/json'
    options.body = JSON.stringify(corps)
  }
  const r = await fetch(chemin, options)
  const texte = await r.text()
  let v = null
  try { v = texte ? JSON.parse(texte) : null } catch { v = texte }
  if (!r.ok) {
    const message = v && typeof v === 'object' ? v.message || v.error : texte
    throw new ErreurApi(r.status, v?.error ?? '', message || `HTTP ${r.status}`)
  }
  return v
}

async function essayer(action, succes) {
  try {
    const v = await action()
    if (succes) notifier(succes)
    return v
  } catch (e) {
    notifier(e.message, true)
    if (e instanceof ErreurApi && e.statut === 401) deconnecter(e.message)
    return undefined
  }
}

function confirmer(libelle, action, classe = 'danger') {
  let arme = null
  const b = h('button', { type: 'button', class: classe }, libelle)
  b.addEventListener('click', () => {
    if (!arme) {
      b.textContent = 'Confirmer ?'
      arme = setTimeout(() => { arme = null; b.textContent = libelle }, 4000)
      return
    }
    clearTimeout(arme)
    arme = null
    b.textContent = libelle
    action()
  })
  return b
}

function bouton(libelle, action, classe = '') {
  return h('button', { type: 'button', class: classe, onclick: action }, libelle)
}

function json(v) {
  return h('pre', {}, JSON.stringify(v, null, 2))
}

function carte(titre, ...enfants) {
  return h('section', { class: 'carte' }, h('h2', {}, titre), ...enfants)
}

function champ(libelle, attributs) {
  return h('label', {}, libelle, h('input', attributs))
}

function valeurs(formulaire) {
  return Object.fromEntries(new FormData(formulaire).entries())
}

function etatService(s) {
  const c = s.containers ?? []
  if (!c.length) return s.legacy_containers?.length ? 'conteneur Dokploy' : 'aucun conteneur'
  return c.map((x) => `${x.state}${x.health ? ` (${x.health})` : ''}${x.up_to_date ? '' : ' · à recréer'}`).join(', ')
}

async function vueServices(zone) {
  const v = await essayer(() => api('GET', '/services'))
  if (!v) return
  const lignes = v.services.map((s) => {
    const action = (chemin, message) => async () => {
      if (await essayer(() => api('POST', `/services/${encodeURIComponent(s.name)}/${chemin}`), message)) afficher('services')
    }
    const tag = h('input', { placeholder: 'tag', size: 10, value: s.tag })
    return h('tr', {},
      h('td', {}, h('strong', {}, s.name), h('div', { class: 'doux' }, `${s.image}:${s.tag}`)),
      h('td', {}, h('span', { class: 'pastille' }, s.desired_state), ' ', etatService(s)),
      h('td', { class: 'actions' },
        bouton('Démarrer', action('start', `${s.name} démarré`)),
        bouton('Arrêter', action('stop', `${s.name} arrêté`)),
        bouton('Redémarrer', action('restart', `${s.name} redémarré`)),
        s.legacy_containers?.length ? confirmer('Reprendre', action('takeover', `reprise de ${s.name} lancée`), 'principal') : null,
        h('div', { class: 'ligne' }, tag, bouton('Déployer', async () => {
          if (await essayer(() => api('POST', `/services/${encodeURIComponent(s.name)}/deployments`, { tag: tag.value.trim() }), `déploiement de ${s.name} lancé`)) afficher('services')
        })),
        bouton('Définition', () => editeurService(zone, s)),
        confirmer('Supprimer', async () => {
          if (await essayer(() => api('DELETE', `/services/${encodeURIComponent(s.name)}`), `${s.name} supprimé`)) afficher('services')
        })))
  })
  zone.append(
    carte('Services',
      v.docker_available ? null : h('p', { class: 'erreur' }, 'Docker est injoignable.'),
      h('div', { class: 'ligne' }, bouton('Nouveau service', () => editeurService(zone, null)), bouton('Actualiser', () => afficher('services'))),
      lignes.length
        ? h('table', {}, h('thead', {}, h('tr', {}, h('th', {}, 'Service'), h('th', {}, 'État'), h('th', {}, 'Actions'))), h('tbody', {}, lignes))
        : h('p', { class: 'doux' }, 'Aucun service. Commencer par l’onglet Import, ou créer un service.')))
}

const MODELE_SERVICE = {
  name: 'exemple',
  image: 'ghcr.io/plblsfr/exemple',
  tag: 'latest',
  env: {},
  networks: ['plbls'],
  volumes: [],
  ports: [],
  strategy: 'recreation',
}

const LECTURE_SEULE = ['containers', 'legacy_containers', 'created_at', 'updated_at', 'origin']

function editeurService(zone, s) {
  const def = s ? Object.fromEntries(Object.entries(s).filter(([k]) => !LECTURE_SEULE.includes(k))) : MODELE_SERVICE
  const texte = h('textarea', { rows: 22, spellcheck: 'false' }, JSON.stringify(def, null, 2))
  const enregistrer = async () => {
    let corps
    try { corps = JSON.parse(texte.value) } catch (e) { notifier(`JSON invalide : ${e.message}`, true); return }
    const r = s
      ? await essayer(() => api('PUT', `/services/${encodeURIComponent(s.name)}`, corps), 'définition enregistrée')
      : await essayer(() => api('POST', '/services', corps), 'service créé')
    if (r) afficher('services')
  }
  zone.prepend(carte(s ? `Définition de ${s.name}` : 'Nouveau service',
    h('p', { class: 'doux' }, 'Champs : voir docs/quai/README.md, section Services. Les variables et secrets se règlent dans l’onglet Coffre.'),
    texte,
    h('div', { class: 'ligne' }, bouton('Enregistrer', enregistrer, 'principal'), bouton('Fermer', () => afficher('services')))))
  window.scrollTo(0, 0)
}

async function vueImport(zone) {
  const sortie = h('div')
  const f = h('form', {},
    h('div', { class: 'ligne' },
      champ('Projet', { name: 'project', placeholder: 'plbls' }),
      champ('Préfixe', { name: 'prefix', placeholder: '' }),
      h('label', {}, h('input', { type: 'checkbox', name: 'from_containers', checked: true }), 'Lire l’environnement des conteneurs existants')),
    h('h3', {}, 'docker-compose.yml'),
    h('textarea', { name: 'compose', rows: 16, spellcheck: 'false', required: true }),
    h('h3', {}, '.env résolu (facultatif)'),
    h('textarea', { name: 'env', rows: 8, spellcheck: 'false' }))
  const demande = () => {
    const v = valeurs(f)
    return {
      compose: v.compose,
      project: v.project?.trim() || undefined,
      env: v.env?.trim() ? v.env : undefined,
      from_containers: f.elements.from_containers.checked,
      prefix: v.prefix?.trim() ?? '',
    }
  }
  const apercu = async () => {
    const r = await essayer(() => api('POST', '/import/compose/preview', demande()))
    if (!r) return
    sortie.replaceChildren(
      h('h3', {}, 'Aperçu'),
      h('p', {}, `Services : ${JSON.stringify(r.summary.services)} · routes : ${JSON.stringify(r.summary.routes)} · variables : ${JSON.stringify(r.summary.variables)}`),
      r.warnings.length ? h('div', {}, h('h3', {}, 'Avertissements'), h('ul', {}, r.warnings.map((w) => h('li', {}, `${w.service ?? ''} ${w.field ?? ''} : ${w.message}`)))) : null,
      h('details', {}, h('summary', {}, 'Détail complet'), json(r)),
      h('div', { class: 'ligne' }, confirmer('Importer', importer, 'principal')))
  }
  const importer = async () => {
    const r = await essayer(() => api('POST', '/import/compose', demande()), 'import terminé : variables ajoutées au brouillon du coffre')
    if (r) sortie.replaceChildren(h('h3', {}, 'Résultat'), h('p', {}, 'Services créés arrêtés. Relire puis appliquer le brouillon (onglet Coffre), puis démarrer ou reprendre chaque service.'), json(r))
  }
  zone.append(carte('Import d’une stack Compose', h('p', { class: 'doux' }, 'Aperçu sans effet, puis import : services, routes, volumes et réseaux adoptés, variables dans le brouillon du coffre.'), f,
    h('div', { class: 'ligne' }, bouton('Aperçu', apercu, 'principal')), sortie))
}

async function vueCoffre(zone, portee) {
  const v = await essayer(() => api('GET', '/vault'))
  if (!v) return
  const brouillon = await essayer(() => api('GET', '/vault/draft'))
  const choix = h('select', { onchange: (e) => afficher('coffre', e.target.value) },
    h('option', { value: '' }, '— portée —'),
    v.scopes.map((s) => h('option', { value: s.scope, selected: s.scope === portee }, `${s.scope} (${s.variables} variables, ${s.secrets} secrets)`)))
  zone.append(carte('Brouillon',
    brouillon?.changes
      ? h('div', {},
        h('p', {}, `${brouillon.changes} changement(s) en attente${brouillon.services.length ? `, services touchés : ${brouillon.services.join(', ')}` : ''}.`),
        brouillon.errors.length ? h('ul', { class: 'erreur' }, brouillon.errors.map((e) => h('li', {}, `opération ${e.operation} : ${e.message}`))) : null,
        h('details', {}, h('summary', {}, 'Changements'), json(brouillon.scopes)),
        h('div', { class: 'ligne' },
          confirmer('Appliquer sans redéployer', async () => { if (await essayer(() => api('POST', '/vault/draft/apply', { redeploy: false }), 'brouillon appliqué')) afficher('coffre', portee) }, 'principal'),
          confirmer('Appliquer et redéployer', async () => { const r = await essayer(() => api('POST', '/vault/draft/apply', { redeploy: true }), 'brouillon appliqué'); if (r) { afficher('coffre', portee); if (r.redeploy) notifier(JSON.stringify(r.redeploy)) } }),
          confirmer('Abandonner', async () => { if (await essayer(() => api('DELETE', '/vault/draft'), 'brouillon abandonné')) afficher('coffre', portee) })))
      : h('p', { class: 'doux' }, 'Aucun changement en attente.')))
  const ajout = h('form', { class: 'ligne' },
    champ('Portée', { name: 'scope', value: portee || 'commun', required: true, size: 14 }),
    champ('Clé', { name: 'key', required: true, size: 22 }),
    champ('Valeur', { name: 'value', size: 30, autocomplete: 'off' }),
    h('label', {}, h('input', { type: 'checkbox', name: 'secret' }), 'secret'),
    h('button', { type: 'submit', class: 'principal' }, 'Ajouter au brouillon'))
  ajout.addEventListener('submit', async (e) => {
    e.preventDefault()
    const f = valeurs(ajout)
    const op = { op: 'set', scope: f.scope.trim(), key: f.key.trim(), value: f.value, secret: ajout.elements.secret.checked }
    if (await essayer(() => api('POST', '/vault/draft', { operations: [op] }), 'ajouté au brouillon')) afficher('coffre', op.scope)
  })
  const collage = h('textarea', { rows: 8, spellcheck: 'false', placeholder: 'CLE=valeur' })
  const porteeCollage = h('input', { value: portee || 'commun', size: 14 })
  const sortieCollage = h('div')
  const corpsCollage = () => ({ scope: porteeCollage.value.trim(), text: collage.value, detect_secrets: true })
  zone.append(carte('Variables et secrets',
    h('div', { class: 'ligne' }, choix),
    ajout,
    h('h3', {}, 'Coller un .env dans une portée'),
    h('div', { class: 'ligne' }, h('label', {}, 'Portée', porteeCollage)),
    collage,
    h('div', { class: 'ligne' },
      bouton('Aperçu', async () => { const r = await essayer(() => api('POST', '/vault/import/preview', corpsCollage())); if (r) sortieCollage.replaceChildren(h('p', {}, JSON.stringify(r.summary)), json(r.entries)) }),
      confirmer('Ajouter au brouillon', async () => { if (await essayer(() => api('POST', '/vault/import', corpsCollage()), 'collage ajouté au brouillon')) afficher('coffre', porteeCollage.value.trim()) }, 'principal')),
    sortieCollage))
  if (!portee) return
  const p = await essayer(() => api('GET', `/vault/scopes/${encodeURIComponent(portee)}`))
  if (!p) return
  const supprimer = (cle) => confirmer('Supprimer', async () => {
    if (await essayer(() => api('POST', '/vault/draft', { operations: [{ op: 'delete', scope: portee, key: cle }] }), 'suppression ajoutée au brouillon')) afficher('coffre', portee)
  })
  const reveler = (cle, cellule) => confirmer('Révéler', async () => {
    const r = await essayer(() => api('POST', `/vault/scopes/${encodeURIComponent(portee)}/${encodeURIComponent(cle)}/reveal`, { confirm: true }))
    if (r) cellule.replaceChildren(h('code', {}, r.value))
  }, '')
  zone.append(carte(`Portée ${portee}`,
    h('table', {}, h('thead', {}, h('tr', {}, h('th', {}, 'Clé'), h('th', {}, 'Valeur'), h('th', {}, 'Utilisée par'), h('th', {}, ''))),
      h('tbody', {}, p.entries.map((e) => {
        const cellule = h('td', {}, e.secret ? h('span', { class: 'doux' }, '•••••• (secret)') : h('code', {}, e.value ?? ''))
        return h('tr', {}, h('td', {}, h('code', {}, e.key)), cellule, h('td', { class: 'doux' }, (e.used_by ?? []).join(', ')),
          h('td', { class: 'actions' }, e.secret ? reveler(e.key, cellule) : null, supprimer(e.key)))
      }))),
    p.inherited?.length ? h('details', {}, h('summary', {}, `${p.inherited.length} variable(s) héritée(s)`), json(p.inherited)) : null))
}

async function vueRoutes(zone) {
  const [v, s] = await Promise.all([essayer(() => api('GET', '/routes')), essayer(() => api('GET', '/services'))])
  if (!v) return
  const f = h('form', { class: 'ligne' },
    champ('Domaine', { name: 'domain', required: true, placeholder: 'exemple.plbls.fr' }),
    champ('Préfixe', { name: 'path_prefix', value: '/', size: 8 }),
    h('label', {}, 'Service', h('select', { name: 'service', required: true }, (s?.services ?? []).map((x) => h('option', { value: x.name }, x.name)))),
    champ('Port', { name: 'port', type: 'number', min: 1, max: 65535, required: true, size: 6 }),
    h('label', {}, h('input', { type: 'checkbox', name: 'websockets' }), 'websockets'),
    h('button', { type: 'submit', class: 'principal' }, 'Ajouter'))
  f.addEventListener('submit', async (e) => {
    e.preventDefault()
    const x = valeurs(f)
    const corps = { domain: x.domain.trim(), path_prefix: x.path_prefix || '/', service: x.service, port: Number(x.port), websockets: f.elements.websockets.checked }
    if (await essayer(() => api('POST', '/routes', corps), 'route ajoutée')) afficher('routes')
  })
  zone.append(carte('Routes du proxy', f,
    h('table', {}, h('thead', {}, h('tr', {}, h('th', {}, 'Domaine'), h('th', {}, 'Cible'), h('th', {}, ''))),
      h('tbody', {}, v.routes.map((r) => h('tr', {},
        h('td', {}, `${r.domain}${r.path_prefix === '/' ? '' : r.path_prefix}`),
        h('td', {}, `${r.service}:${r.port}`, r.target ? h('span', { class: 'doux' }, ` (${r.target})`) : h('span', { class: 'erreur' }, ' (sans cible)')),
        h('td', { class: 'actions' }, confirmer('Supprimer', async () => { if (await essayer(() => api('DELETE', `/routes/${r.id}`), 'route supprimée')) afficher('routes') }))))))))
}

async function vueEtat(zone) {
  const [r, j] = await Promise.all([essayer(() => api('GET', '/reconciliation')), essayer(() => api('GET', '/audit?limit=50'))])
  if (r) {
    zone.append(carte('Réconciliation',
      h('p', { class: 'doux' }, `Vérifiée le ${r.checked_at} : ${r.services} services, ${r.managed_containers} conteneurs gérés, ${r.ignored_containers} ignorés.`),
      r.drifts.length ? h('ul', {}, r.drifts.map((d) => h('li', {}, h('span', { class: 'pastille' }, d.kind), ' ', d.service ?? d.container ?? '', ' : ', d.message))) : h('p', { class: 'ok' }, 'Aucun écart.')))
  }
  if (j) {
    zone.append(carte('Journal d’audit',
      h('table', {}, h('tbody', {}, j.entries.map((e) => h('tr', {},
        h('td', { class: 'doux' }, e.at), h('td', {}, e.name || e.sub), h('td', {}, `${e.action} ${e.target}`),
        h('td', { class: e.result === 'ok' ? 'ok' : 'erreur' }, e.result, e.message ? ` : ${e.message}` : '')))))))
  }
}

async function vueApi(zone) {
  const methode = h('select', {}, ['GET', 'POST', 'PUT', 'DELETE'].map((m) => h('option', {}, m)))
  const chemin = h('input', { value: '/services', size: 40 })
  const corps = h('textarea', { rows: 10, spellcheck: 'false', placeholder: 'corps JSON (facultatif)' })
  const sortie = h('div')
  const envoyer = async () => {
    let c
    if (corps.value.trim()) {
      try { c = JSON.parse(corps.value) } catch (e) { notifier(`JSON invalide : ${e.message}`, true); return }
    }
    try {
      sortie.replaceChildren(json(await api(methode.value, chemin.value.trim(), c)))
    } catch (e) {
      sortie.replaceChildren(h('p', { class: 'erreur' }, `${e.statut ?? ''} ${e.code ?? ''} : ${e.message}`))
    }
  }
  zone.append(carte('API brute',
    h('p', { class: 'doux' }, 'Toute route de docs/quai/openapi.yaml (sauvegardes, registre, DNS, volumes, réseaux…), avec les droits complets de la console.'),
    h('div', { class: 'ligne' }, methode, chemin, bouton('Envoyer', envoyer, 'principal')),
    corps, sortie))
}

const VUES = {
  services: ['Services', vueServices],
  import: ['Import', vueImport],
  coffre: ['Coffre', vueCoffre],
  routes: ['Routes', vueRoutes],
  etat: ['Écarts et journal', vueEtat],
  api: ['API brute', vueApi],
}

let courante = 'services'

async function afficher(vue, argument) {
  courante = vue
  for (const b of onglets.children) {
    if (b.dataset.vue === vue) b.setAttribute('aria-current', 'page')
    else b.removeAttribute('aria-current')
  }
  const zone = h('div')
  contenu.replaceChildren(zone)
  await VUES[vue][1](zone, argument)
}

function deconnecter(message = '') {
  jeton = ''
  garderJeton('')
  onglets.hidden = true
  document.getElementById('deconnexion').hidden = true
  document.getElementById('connexion').hidden = false
  document.getElementById('erreur-connexion').textContent = message
  contenu.replaceChildren()
}

async function connecter() {
  try {
    const moi = await api('GET', '/me')
    if (!moi.permissions?.admin) throw new Error('ce jeton n’a pas les droits d’administration')
    const sante = await api('GET', '/healthz')
    document.getElementById('version').textContent = `Quai ${sante.version} · ${moi.name}`
  } catch (e) {
    deconnecter(e.message)
    return
  }
  garderJeton(jeton)
  document.getElementById('connexion').hidden = true
  document.getElementById('deconnexion').hidden = false
  onglets.hidden = false
  onglets.replaceChildren(...Object.entries(VUES).map(([cle, [libelle]]) => {
    const b = bouton(libelle, () => afficher(cle))
    b.dataset.vue = cle
    return b
  }))
  afficher(courante)
}

document.getElementById('formulaire-jeton').addEventListener('submit', (e) => {
  e.preventDefault()
  jeton = document.getElementById('jeton').value.trim()
  document.getElementById('jeton').value = ''
  connecter()
})
document.getElementById('deconnexion').addEventListener('click', () => deconnecter())
if (jeton) connecter()
