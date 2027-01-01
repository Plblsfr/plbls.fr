import AxeBuilder from '@axe-core/playwright'
import { expect, type Page, type Route, test } from '@playwright/test'

const AT = '2026-12-28T19:00:00Z'
const MOI = { sub: 'kc-camille', name: 'Camille', plbls: 'https://plbls.fr', gateway: 'https://api.plbls.fr/security', lock_minutes: 10, version: '0.1.0' }
const NOMS = ['security', 'aegis', 'estompe-api', 'web']
const DEMANDE = { id: 'd1', sub: 'kc-mallory', name: 'Mallory', permission: 'estompe:access', created_at: AT }
const permission = (key: string, label: string) => ({ name: `tirelire:${key}`, key, label, category: '', description: '', resource_type: null, open_default: false, obsolete_at: null, rules_count: 0 })
const ROLE = { id: 'r1', name: 'Budget', description: '', system: null, accounts_count: 0, groups_count: 0, rules_count: 0 }

const place = (service: string, p = {}) => ({ service, in_coolify: true, deployed: true, filled: true, locked: false, value: null, ...p })
const variable = (name: string, services: string[], v = {}, p = {}) => ({ name, role: `Rôle de ${name}`, known: true, secret: true, optional: false, external: false, loss: null, note: null, advised_days: null, filled: true, differs: false, locked: false, vault: false, in_coolify: true, changed_at: AT, value: null, same: null, places: services.map((s) => place(s, p)), ...v })
const VARIABLES = {
  stored: 1, age: 0,
  services: [...NOMS, 'vigie'].map((name) => ({ name, deployed: name !== 'vigie' })),
  variables: [
    variable('AEGIS_TOKEN', ['aegis', 'security'], { same: 1 }),
    variable('AEGIS_PORT', ['aegis'], { secret: false, value: '8080', in_coolify: false }, { value: '8080', in_coolify: false }),
    variable('SECURITY_CLE', ['security'], { same: 2, loss: 'Les fichiers chiffrés deviennent illisibles.' }),
    variable('SECURITY_VIEUX_TOKEN', ['security'], { advised_days: 30, changed_at: '2020-01-01T00:00:00Z' }),
    variable('WEB_TOKEN', ['web'], { same: 2 }),
    variable('WEB_URL', ['web'], { secret: false, filled: false }, { filled: false, in_coolify: false }),
  ],
  pending: [] as string[], rotations: {}, groups: [], sites: [],
}

const COMPOSES = {
  composes: [
    { service: 'aegis', path: 'deploy/applis/aegis.yml', seen: 'e-aegis', lost: ['réseau local'], missing: [], changes: [
      { path: ['services', 'aegis', 'image'], kind: 'changed', before: ['ghcr.io/exemple/aegis:1'], after: ['ghcr.io/exemple/aegis:2'] },
      { path: ['services', 'aegis', 'networks', 'redis-net'], kind: 'added', before: [], after: [] },
      { path: ['networks', 'local'], kind: 'removed', before: ['external: true'], after: [] },
    ] },
    { service: 'web', path: 'deploy/applis/web.yml', seen: 'e-web', lost: [], missing: [], changes: [{ path: ['services', 'web', 'read_only'], kind: 'added', before: [], after: ['true'] }] },
    { service: 'security', path: 'deploy/applis/auth-gateway.yml', seen: 'e-security', lost: [], missing: ['PROXY_NETWORK'], changes: [{ path: ['networks', 'proxy', 'name'], kind: 'changed', before: ['proxy'], after: ['reseau'] }] },
  ],
  absent: ['radarr'], pending: [] as string[],
}

async function simuler(page: Page, moi: (r: Route) => Promise<void> = (r) => r.fulfill({ json: MOI }), refus = '') {
  const ecrits: { methode: string; chemin: string; corps: unknown }[] = []
  let demandes = [DEMANDE]
  let livraison: unknown = null
  let enAttente: string[] = []
  let composes = COMPOSES
  await page.route('**/api/**', (r) => {
    const q = r.request()
    const chemin = new URL(q.url()).pathname
    if (q.method() !== 'GET') ecrits.push({ methode: q.method(), chemin, corps: q.postDataJSON() })
    if (chemin === '/api/moi') return moi(r)
    if (chemin === '/api/attente') return r.fulfill({ json: { total: demandes.length, missing: [], access: demandes, requests: [], reports: [], monitors: [], alerts: [] } })
    if (chemin === '/api/aegis/v1/admin/accounts/kc-mallory/access') { demandes = []; return r.fulfill({ json: { can_enter: true } }) }
    if (chemin === '/api/aegis/v1/admin/catalog') return r.fulfill({ json: { apps: [{ key: 'tirelire', name: 'Tirelire', permissions: [permission('access', 'Ouvrir Tirelire')], resource_types: [] }] } })
    if (chemin === '/api/aegis/v1/admin/roles') return r.fulfill({ json: [ROLE] })
    if (chemin === '/api/aegis/v1/admin/roles/r1') return r.fulfill({ json: { ...ROLE, rules: [], bindings: [] } })
    if (chemin === '/api/deploiement/services') return r.fulfill({ json: { services: NOMS.map((name) => ({ uuid: name, name, running: true, status: 'running' })), order: [['security', 'aegis'], ['web']] } })
    if (chemin === '/api/deploiement/historique') return r.fulfill({ json: [] })
    if (chemin === '/api/deploiement/lancer') {
      const { steps } = q.postDataJSON() as { steps: string[][] }
      livraison = { finished: false, stopping: false, warning: null, seconds: 75, tasks: steps.flatMap((e, i) => e.map((uuid) => ({ uuid, name: uuid, step: i + 1, state: i ? 'attente' : 'en-cours', message: null, seconds: i ? null : 62 }))) }
      return r.fulfill({ status: 204 })
    }
    if (chemin === '/api/composes') {
      if (q.method() === 'GET') return r.fulfill({ json: composes })
      const faits = Object.keys((q.postDataJSON() as { seen: Record<string, string> }).seen)
      composes = { ...composes, composes: composes.composes.filter((c) => !faits.includes(c.service)), pending: faits }
      return r.fulfill({ status: 204 })
    }
    if (chemin === '/api/variables') return r.fulfill({ json: { ...VARIABLES, pending: enAttente } })
    if (chemin === '/api/variables/reveler') return r.fulfill({ json: { value: 'valeur-lue' } })
    if (chemin === '/api/variables/appliquer') {
      if (refus) return r.fulfill({ status: 502, json: { error: 'coolify', message: refus } })
      const { save_only, changes } = q.postDataJSON() as { save_only: boolean; changes: { to: string[] }[] }
      const touches = [...enAttente, ...changes.flatMap((c) => c.to)]
      enAttente = save_only ? touches : []
      return r.fulfill({ json: { restarting: save_only ? [] : touches } })
    }
    if (chemin.startsWith('/api/variables/reglages/')) return r.fulfill({ status: 204 })
    if (chemin === '/api/deploiement') return r.fulfill({ json: { current: livraison } })
    return r.fulfill({ status: 404, json: { error: 'not_found', message: 'Rien ici' } })
  })
  return ecrits
}

const glisser = async (page: Page, nom: string, x: number, y: number) => {
  const rond = page.locator(`.med[aria-label="${nom}"] .rd`)
  await rond.hover()
  const jeton = (await rond.boundingBox())!
  const plateau = (await page.locator('.ad-plateau').boundingBox())!
  await page.mouse.move(jeton.x + 28, jeton.y + 28)
  await page.mouse.down()
  await page.mouse.move(plateau.x + x * plateau.width, plateau.y + y * plateau.height, { steps: 10 })
  await page.mouse.up()
}

test('sans le rôle ou sans double authentification, rien ne s’ouvre', async ({ page }) => {
  let error = 'not_admin'
  await simuler(page, (r) => r.fulfill({ status: 403, json: { error, message: '', name: 'Sarah', gateway: MOI.gateway, plbls: MOI.plbls } }))
  await page.goto('/')
  await expect(page.getByRole('heading', { name: 'Ce compte n\'administre pas Plbls' })).toBeVisible()
  await expect(page.getByRole('navigation')).toHaveCount(0)
  error = 'second_factor'
  await page.reload()
  await expect(page.getByRole('heading', { name: 'Protège ton compte avant d\'entrer' })).toBeVisible()
})

test('verrouillée : la clé d’accès ou le code ouvre, et le bouton referme', async ({ page }) => {
  let ouverte = false
  const recus: Record<string, unknown>[] = []
  await simuler(page, (r) => (ouverte ? r.fulfill({ json: MOI }) : r.fulfill({ status: 401, json: { error: 'locked', message: '', name: 'Camille', gateway: MOI.gateway, plbls: MOI.plbls } })))
  await page.route('**/api/verrou', (r) => {
    if (r.request().method() === 'DELETE') { ouverte = false; return r.fulfill({ status: 204 }) }
    const corps = r.request().postDataJSON()
    recus.push(corps)
    ouverte = !!corps.signature || corps.otp === '123456'
    return ouverte ? r.fulfill({ status: 204 }) : r.fulfill({ status: 403, json: { error: 'wrong_password', message: 'Le code est incorrect.' } })
  })
  const cdp = await page.context().newCDPSession(page)
  await cdp.send('WebAuthn.enable')
  const { authenticatorId } = await cdp.send('WebAuthn.addVirtualAuthenticator', { options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true } })
  let passkey: unknown = null
  await page.route('**/api/verrou/defi', (r) => r.fulfill({ json: { passkey, otp: true } }))
  await page.goto('http://localhost:4330/#/personnes/roles')
  await expect(page.getByRole('heading', { name: 'Tanière est verrouillée' })).toBeVisible()
  await expect(page.getByRole('navigation')).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Déverrouiller', exact: true })).toHaveCount(0)
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([])
  await page.getByLabel('Mot de passe').fill('secret')
  await page.getByLabel('Code de double authentification').fill('000000')
  await page.getByRole('button', { name: 'Déverrouiller avec le code' }).click()
  await expect(page.getByText('Le code est incorrect.')).toBeVisible()
  await page.getByLabel('Code de double authentification').fill('123456')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('checkbox', { name: 'Tirelire' })).toBeVisible()

  const id = await page.evaluate(async () => ((await navigator.credentials.create({ publicKey: { challenge: new Uint8Array(32), rp: { id: 'localhost', name: 't' }, user: { id: new Uint8Array([1]), name: 'c', displayName: 'c' }, pubKeyCredParams: [{ type: 'public-key', alg: -7 }], authenticatorSelection: { residentKey: 'required', userVerification: 'required' } } })) as PublicKeyCredential).id)
  passkey = { challenge: 'ZGVmaQ', rpId: 'localhost', allowCredentials: [{ type: 'public-key', id }], userVerification: 'required' }
  await page.getByRole('button', { name: 'Verrouiller' }).click()
  await page.getByRole('button', { name: 'Déverrouiller', exact: true }).click()
  await expect(page.getByRole('checkbox', { name: 'Tirelire' })).toBeVisible()
  expect(recus.at(-1)).toEqual({ id, client_data: expect.any(String), authenticator_data: expect.any(String), signature: expect.any(String) })
  await cdp.send('WebAuthn.removeVirtualAuthenticator', { authenticatorId })
})

test('dans l’appli Android : le code enregistre le téléphone, puis l’empreinte ouvre à chaque ouverture', async ({ page }) => {
  let ouverte = true
  let signature: string | undefined = 'signe'
  const appels: string[] = []
  await page.exposeFunction('signature', () => signature)
  await page.addInitScript(() => {
    const pont = { onmessage: null as ((e: { data: string }) => void) | null, postMessage: async (texte: string) => {
      const { id, action, defi } = JSON.parse(texte)
      const signer = async () => { const s = await (window as unknown as { signature: () => Promise<string | undefined> }).signature(); return s ? { signature: `${s}:${defi}` } : { erreur: 'annule' } }
      const r = action === 'ouverture' ? { nouvelle: true } : action === 'creer' ? { cle: 'BA==', nom: 'Pixel' } : await signer()
      pont.onmessage?.({ data: JSON.stringify({ id, ...r }) })
    } }
    Object.assign(window, { taniereAppli: pont })
  })
  await simuler(page, (r) => (ouverte ? r.fulfill({ json: MOI }) : r.fulfill({ status: 401, json: { error: 'locked', message: '', name: 'Camille', gateway: MOI.gateway, plbls: MOI.plbls } })))
  await page.route('**/api/verrou**', (r) => {
    ouverte = r.request().method() === 'POST'
    return r.fulfill({ status: 204 })
  })
  await page.route('**/api/verrou/**', (r) => {
    const q = r.request()
    const chemin = new URL(q.url()).pathname.replace('/api/verrou/', '')
    if (chemin === 'defi') return r.fulfill({ json: { passkey: null, otp: true } })
    if (q.method() === 'GET') return r.fulfill({ json: [{ id: 'a1', name: 'Pixel', created_at: AT, used_at: null }] })
    appels.push(`${q.method()} ${chemin} ${q.postData() ?? ''}`)
    if (chemin === 'appareils') return r.fulfill({ status: 201, json: { id: 'a1' } })
    if (chemin.endsWith('/defi')) return r.fulfill({ json: { challenge: 'xyz' } })
    if (chemin.endsWith('/ouvrir')) ouverte = true
    return r.fulfill({ status: 204 })
  })
  await page.goto('/#/reglages/telephones')
  await expect(page.getByRole('checkbox', { name: 'Ouvrir avec l’empreinte la prochaine fois' })).toBeChecked()
  await expect(page.getByRole('button', { name: 'Déverrouiller', exact: true })).toHaveCount(0)
  await page.getByLabel('Mot de passe').fill('secret')
  await page.getByLabel('Code de double authentification').fill('123456')
  await page.keyboard.press('Enter')
  await expect(page.getByText('Ce téléphone · Ajouté le')).toBeVisible()
  expect(appels.splice(0)).toEqual(['POST appareils {"key":"BA==","name":"Pixel"}'])

  await page.reload()
  await expect(page.getByText('Ce téléphone · Ajouté le')).toBeVisible()
  expect(appels.splice(0)).toEqual([expect.stringMatching(/^POST appareils\/a1\/defi/), 'POST appareils/a1/ouvrir {"signature":"signe:xyz"}'])

  signature = undefined
  await page.reload()
  await expect(page.getByText('Le déverrouillage a été annulé. Tu peux réessayer.')).toBeVisible()
  await expect(page.getByLabel('Mot de passe')).toBeVisible()
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([])
  signature = 'signe'
  await page.getByRole('button', { name: 'Déverrouiller', exact: true }).click()
  await page.getByRole('button', { name: 'Retirer' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Retirer' }).click()
  await expect.poll(() => appels.at(-1)).toBe('DELETE appareils/a1 ')
})

test('l’accueil donne l’accès à une personne qui attend', async ({ page }) => {
  const ecrits = await simuler(page)
  await page.goto('/')
  await page.getByRole('button', { name: /^Donner l'accès : Mallory/ }).click()
  await expect(page.getByText('Rien n\'attend')).toBeVisible()
  expect(ecrits.map((e) => `${e.methode} ${e.chemin}`)).toContain('POST /api/aegis/v1/admin/accounts/kc-mallory/access')
})

test('l’accueil montre le service en panne et le NAS, et ce qui attend passe en premier sur téléphone', async ({ page }) => {
  await simuler(page)
  const site = (id: number, name: string, state: string) => ({ id, name, group: '', kind: 'http', target: 'https://exemple.fr', expected_status: null, expected_text: null, interval_s: 60, timeout_s: 5, public: true, active: true, state, since: AT, latency_ms: 12, error: null, checked_at: AT })
  await page.route('**/api/vigie/api/monitors', (r) => r.fulfill({ json: [site(1, 'Entracte', 'up'), site(2, 'Voyages', 'down')] }))
  await page.route('**/api/grenier/latest', (r) => r.fulfill({ json: { received_at: AT, age: 5, measurement: { horodatage: AT, pi: { temperatureC: 50, bridage: '0x0', chargeCpu: 0.2, ramUtiliseePct: 30, uptimeS: 9000 }, disques: [{ nom: 'A', temperatureC: 38, smartOk: true, secteursReallouees: 0, secteursEnAttente: 0 }, { nom: 'B', temperatureC: 41, smartOk: true, secteursReallouees: 0, secteursEnAttente: 0 }], volume: { totalOctets: 4e12, libreOctets: 3e12, erreursBtrfs: 0 }, onduleur: { etat: 'OL', batteriePct: 100, autonomieS: 2400 } } } }))
  await page.goto('/')
  const etat = page.getByRole('region', { name: 'État des serveurs' })
  await expect(etat).toContainText('1 service en panne')
  await expect(etat).toContainText('3 To sur 4 To')
  await expect(etat).toContainText('41 °C')
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([])
  await page.setViewportSize({ width: 390, height: 844 })
  const haut = async (nom: string) => (await page.getByRole('region', { name: nom }).boundingBox())!.y
  expect(await haut('À traiter')).toBeLessThan(await haut('État des serveurs'))
  expect(await haut('État des serveurs')).toBeLessThan(await haut('Derniers évènements'))
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  await etat.getByRole('link', { name: 'Voyages En panne' }).click()
  await expect(page).toHaveURL(/surveillance=2/)
})

test('le menu tient sur un écran de 900 px de haut, le nom ouvre le compte', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await simuler(page)
  await page.goto('/')
  await expect(page.getByRole('heading', { level: 1, name: '1 chose attend ta réponse' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Verrouiller' })).toBeInViewport({ ratio: 1 })
  expect(await page.locator('.ad-cote').evaluate((e) => e.scrollHeight <= e.clientHeight)).toBe(true)
  await page.getByRole('button', { name: 'Camille' }).click()
  await expect(page.getByRole('menuitem', { name: 'Ouvrir Plbls' })).toBeVisible()
  await expect(page.getByRole('menuitem', { name: 'Se déconnecter' })).toBeVisible()
  await page.getByRole('menuitem', { name: 'Passer au sombre' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([])
})

test('la liste des comptes reste à côté de la fiche, et garde la recherche', async ({ page }) => {
  await simuler(page)
  const compte = (sub: string, display_name: string, p = {}) => ({ sub, display_name, email: null, last_seen_at: AT, in_keycloak: true, suspended: false, roles_count: 0, groups_count: 0, allows_count: 0, denies_count: 0, can_enter: true, roles: [], ...p })
  const comptes = [compte('kc-mallory', 'Mallory', { can_enter: false, roles: undefined, email: 'mallory@exemple.fr' }), compte('kc-sarah', 'Sarah', { roles: ['Budget', 'Famille'] })]
  await page.route('**/api/aegis/v1/admin/accounts**', (r) => {
    const sub = new URL(r.request().url()).pathname.split('/')[6]
    const account = comptes.find((c) => c.sub === sub)
    if (!sub) return r.fulfill({ json: { accounts: comptes, total: 2, from_keycloak: 0 } })
    return r.fulfill({ json: r.request().url().endsWith('/effective') ? { account, permissions: [] } : { account, bindings: [], groups: [], rules: [], group_bindings: [] } })
  })
  await page.route('**/api/aegis/v1/admin/audit**', (r) => r.fulfill({ json: [] }))
  await page.route('**/api/admin/signalements**', (r) => r.fulfill({ json: [{ id: 's1', title: 'Le son se coupe', author: 'Sarah', status: 'new', created_at: AT, service: 'estompe', category: 'vocal', platform: 'android', duplicate_of: null, seen: false }] }))
  await page.goto('/#/personnes?q=a')
  const liste = page.getByRole('navigation', { name: 'Comptes' })
  await expect(liste.getByRole('link', { name: /Mallory.*mallory@exemple\.fr.*Demande/ })).toHaveAttribute('aria-current', 'page')
  await liste.getByRole('link', { name: /Sarah.*Budget, Famille/ }).click()
  await expect(page).toHaveURL(/personnes\/comptes\/kc-sarah\?q=a$/)
  await expect(page.getByRole('heading', { name: 'Sarah' })).toBeVisible()
  await expect(page.getByRole('link', { name: /Le son se coupe/ })).toHaveAttribute('href', '#/personnes/retours?signalement=s1')
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([])
  await page.setViewportSize({ width: 390, height: 844 })
  await expect(liste).toBeHidden()
  await page.getByRole('link', { name: 'Comptes', exact: true }).last().click()
  await expect(liste).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Sarah' })).toBeHidden()
})

test('Médias réunit les demandes d’Entracte et les outils de Régie', async ({ page }) => {
  await simuler(page)
  await page.route('**/api/attente', (r) => r.fulfill({ json: { total: 1, missing: [], access: [], reports: [], monitors: [], alerts: [], requests: [{ id: '3', kind: 'movie', tmdb_id: 1, seasons: null, title: 'Le Refuge', year: 2018, poster_url: null, state: 'en_attente', reason: null, created_at: AT, updated_at: AT, requesters: [] }] } }))
  await page.route('**/api/entracte/admin/status', (r) => r.fulfill({ json: { sync: [], transcoding: { requested: 'cpu', active: 'cpu', message: null, running: 0 }, configured: { radarr: true, sonarr: true, tmdb: true, push: true } } }))
  await page.route('**/api/entracte/admin/requests**', (r) => r.fulfill({ json: { items: [] } }))
  await page.route('**/api/entracte/admin/arr/*', (r) => r.fulfill({ json: { items: [], errors: [], totals: {}, services: { radarr: true, sonarr: true } } }))
  await page.route('**/api/regie/admin/tools', (r) => r.fulfill({ json: { tools: [], suggestions: [] } }))
  await page.route('**/api/regie/admin/status', (r) => r.fulfill({ json: { services: [], indexers: [], disks: [], queue: [] } }))
  await page.goto('/')
  await page.getByRole('navigation', { name: 'Pages' }).getByRole('link', { name: /^Médias/ }).click()
  const onglets = page.getByRole('navigation', { name: 'Médias', exact: true })
  await expect(onglets.getByRole('link')).toHaveText(['Demandes · 1', 'Catalogue', 'Téléchargements', 'Partage', 'Serveur'])
  await expect(page.getByText('Aucune demande en attente.')).toBeVisible()
  await onglets.getByRole('link', { name: 'Catalogue' }).click()
  await page.getByRole('navigation', { name: 'Catalogue' }).getByRole('link', { name: 'Manquants' }).click()
  await expect(page).toHaveURL(/#\/medias\/manquants$/)
  await expect(onglets.getByRole('link', { name: 'Catalogue' })).toHaveAttribute('aria-current', 'page')
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([])
  await onglets.getByRole('link', { name: 'Serveur' }).click()
  await page.getByRole('navigation', { name: 'Serveur' }).getByRole('link', { name: 'Outils' }).click()
  await expect(page.getByRole('button', { name: 'Ajouter un outil' })).toBeVisible()
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([])
})

test('un interrupteur donne un service à un rôle', async ({ page }) => {
  const ecrits = await simuler(page)
  await page.goto('/#/personnes/roles')
  await page.getByRole('checkbox', { name: 'Tirelire' }).click()
  await page.getByRole('button', { name: 'Enregistrer' }).click()
  await expect.poll(() => ecrits.find((e) => e.methode === 'PUT')).toMatchObject({ chemin: '/api/aegis/v1/admin/roles/r1', corps: { name: 'Budget', rules: [{ permission: 'tirelire:access', resource: '*', effect: 'allow' }] } })
})

test('le plateau : un jeton lâché hors du cadre laisse le clavier choisir', async ({ page }) => {
  await simuler(page)
  await page.goto('/#/services/deploiement')
  await glisser(page, 'aegis', -0.05, 0.5)
  await page.locator('.med[aria-label="estompe-api"]').press('Enter')
  await expect(page.locator('.med[aria-label="estompe-api"]')).toHaveAttribute('aria-pressed', 'true')
})

test('le plateau : glisser change les étapes, lancer les envoie dans cet ordre', async ({ page }) => {
  const ecrits = await simuler(page)
  await page.goto('/#/services/deploiement')
  const plateau = page.locator('.ad-plateau')
  await expect(plateau).toHaveAttribute('aria-label', /Étape 1 : security, aegis\. Étape 2 : web/)
  await glisser(page, 'aegis', 0.5, 0.92)
  await expect(plateau).toHaveAttribute('aria-label', /Étape 1 : security\. Étape 2 : web/)
  await page.locator('.med[aria-label="estompe-api"]').press('Enter')
  await page.getByRole('button', { name: 'Nouvelle étape' }).click()
  await expect(plateau).toHaveAttribute('aria-label', /Étape 1 : security\. Étape 2 : web\. Étape 3 : estompe-api/)
  await page.getByRole('button', { name: 'Déployer 3 services' }).click()
  await expect(page.getByRole('heading', { name: 'Étape 1 sur 3' })).toBeVisible()
  await expect(page.locator('.ad-chrono')).toHaveText(/1:15\s*depuis le départ/)
  await expect(page.getByRole('button', { name: 'security, 1:02' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'web', exact: true })).toBeVisible()
  expect(ecrits.at(-1)).toEqual({ methode: 'POST', chemin: '/api/deploiement/lancer', corps: { steps: [['security'], ['web'], ['estompe-api']] } })
})

const envoye = (ecrits: { chemin: string; corps: unknown }[]) => ecrits.find((e) => e.chemin === '/api/variables/appliquer')?.corps

test('variables : remplir, renouveler, ajouter et redéployer en un envoi', async ({ page }) => {
  const ecrits = await simuler(page)
  await page.goto('/#/services/variables')
  await page.getByRole('region', { name: 'À remplir' }).getByRole('button', { name: /WEB_URL/ }).click()
  await page.getByLabel('Valeur', { exact: true }).fill('https://exemple.fr')
  await page.getByLabel('Valeur', { exact: true }).press('Enter')
  await expect(page.getByRole('region', { name: 'À remplir' })).toHaveCount(0)
  await page.getByRole('region', { name: 'À renouveler' }).getByRole('button', { name: 'Renouveler SECURITY_VIEUX_TOKEN' }).click()
  await expect(page.getByRole('region', { name: 'À renouveler' })).toHaveCount(0)
  await page.getByRole('button', { name: 'Ajouter une variable à aegis' }).click()
  await page.getByLabel('Nom', { exact: true }).fill('limite=12')
  await expect(page.getByText('Sera enregistrée sous AEGIS_LIMITE')).toBeVisible()
  await expect(page.getByLabel('Valeur', { exact: true })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.getByLabel('Nom', { exact: true })).toBeFocused()
  expect(envoye(ecrits)).toBeUndefined()
  await page.getByRole('button', { name: 'Redéployer 3 services' }).click()
  await expect(page.getByRole('button', { name: /^Redéployer/ })).toHaveCount(0)
  expect(envoye(ecrits)).toEqual({ save_only: false, changes: [
    { name: 'SECURITY_VIEUX_TOKEN', value: expect.stringMatching(/^[A-Za-z0-9]{48}$/), to: ['security'], remove: [] },
    { name: 'WEB_URL', value: 'https://exemple.fr', to: ['web'], remove: [] },
    { name: 'AEGIS_LIMITE', value: '12', to: ['aegis'], remove: [] },
  ] })
})

test('variables : l’œil lit un secret, une perte se confirme, un échec garde les changements', async ({ page }) => {
  const ecrits = await simuler(page, undefined, 'security n\'a pas été enregistré.')
  await page.goto('/#/services/variables')
  const security = page.getByRole('region', { name: 'security', exact: true })
  await security.getByRole('button', { name: /CLE.*Perte de données/ }).click()
  await security.getByRole('button', { name: 'Voir la valeur' }).click()
  await expect(security.getByLabel('Valeur', { exact: true })).toHaveValue('valeur-lue')
  await security.getByLabel('Valeur', { exact: true }).fill('neuve')
  await page.getByRole('button', { name: 'Redéployer 1 service' }).click()
  await expect(page.getByText('Les fichiers chiffrés deviennent illisibles.').last()).toBeVisible()
  expect(envoye(ecrits)).toBeUndefined()
  await page.getByRole('button', { name: 'Perdre et redéployer' }).click()
  await expect(page.getByText('security n\'a pas été enregistré.')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Redéployer 1 service' })).toBeVisible()
})

test('variables : un doublon se partage, une variable partagée se donne à un autre service', async ({ page }) => {
  const ecrits = await simuler(page)
  await page.goto('/#/services/variables')
  await page.getByRole('region', { name: 'En double' }).getByRole('button', { name: 'Partager' }).click()
  await expect(page.getByRole('region', { name: 'En double' })).toHaveCount(0)
  expect(ecrits.at(-1)).toEqual({ methode: 'PUT', chemin: '/api/variables/reglages/groups', corps: [{ names: ['SECURITY_CLE', 'WEB_TOKEN'], shared: true, name: 'SECURITY_CLE' }] })
  await page.getByRole('region', { name: 'Partagées' }).getByRole('button', { name: /^AEGIS_TOKEN/ }).click()
  await page.getByRole('checkbox', { name: 'web', exact: true }).press('Space')
  await page.getByRole('button', { name: 'Redéployer 1 service' }).click()
  await expect.poll(() => envoye(ecrits)).toEqual({ save_only: false, changes: [{ name: 'AEGIS_TOKEN', to: ['web'], remove: [] }] })
})

test('variables : enregistrer ne redémarre rien, le redéploiement se fait plus tard', async ({ page }) => {
  const ecrits = await simuler(page)
  await page.goto('/#/services/variables')
  await page.getByRole('region', { name: 'web', exact: true }).getByRole('button', { name: /URL/ }).click()
  await page.getByLabel('Valeur', { exact: true }).fill('https://exemple.fr')
  await page.getByRole('button', { name: 'Enregistrer', exact: true }).click()
  await expect(page.getByText('Enregistré dans Coolify, rien n’a redémarré')).toBeVisible()
  await expect(page.getByText('web garde ses anciens réglages jusqu’au redéploiement.')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Enregistrer', exact: true })).toHaveCount(0)
  await page.getByRole('button', { name: 'Redéployer 1 service' }).click()
  await expect(page.getByText('Enregistré, pas encore pris')).toHaveCount(0)
  expect(ecrits.at(-1)?.corps).toEqual({ save_only: false, changes: [] })
})

test('composes : ce qui change se lit, une perte se confirme, tout s’enregistre d’un coup', async ({ page }) => {
  const ecrits = await simuler(page)
  await page.goto('/#/services/deploiement')
  await expect(page.getByText('3 composes diffèrent du dépôt.')).toBeVisible()
  await page.getByRole('link', { name: 'Voir', exact: true }).click()
  const zone = page.getByRole('region', { name: 'Composes' })
  await expect(zone.getByText('pas comparés : radarr.')).toBeVisible()
  await expect(zone.getByRole('button', { name: 'Enregistrer le compose de security' })).toBeDisabled()
  await zone.getByText('aegis', { exact: true }).click()
  await expect(zone.getByText('ghcr.io/exemple/aegis:2')).toBeVisible()
  await zone.getByRole('button', { name: 'Enregistrer les 2' }).click()
  await expect(page.getByText('aegis : réseau local')).toBeVisible()
  await page.getByRole('button', { name: 'Revenir' }).click()
  expect(ecrits).toEqual([])
  await zone.getByRole('button', { name: 'Enregistrer les 2' }).click()
  await page.getByRole('button', { name: 'Retirer et enregistrer' }).click()
  await expect(zone.getByText('Déploie aegis et web pour que les changements s’appliquent.')).toBeVisible()
  expect(ecrits).toEqual([{ methode: 'POST', chemin: '/api/composes', corps: { seen: { aegis: 'e-aegis', web: 'e-web' } } }])
})

test('déploiement : la page attend le retour de Tanière', async ({ page }) => {
  await simuler(page)
  const elle = (finished: boolean, state: string) => ({ json: { current: { finished, stopping: false, warning: null, seconds: 60, tasks: [{ uuid: 'taniere', name: 'taniere', step: 1, state, message: null, seconds: null }] } } })
  let reponse: Parameters<Route['fulfill']>[0] = elle(false, 'en-cours')
  await page.route('**/api/deploiement', (r) => r.fulfill(reponse))
  await page.goto('/#/services/deploiement')
  await expect(page.getByRole('heading', { name: 'Tanière redémarre' })).toBeVisible()
  reponse = { status: 502, body: '' }
  await page.waitForResponse((r) => r.url().endsWith('/api/deploiement') && r.status() === 502)
  await expect(page.getByRole('heading', { name: 'Tanière redémarre' })).toBeVisible()
  await expect(page.locator('.ad-chrono')).toHaveText(/1:0[1-9]/)
  reponse = elle(true, 'ok')
  await expect(page.getByText('Tanière est revenue')).toBeVisible()
})

test('variables : la dernière liste s’affiche tout de suite, les valeurs fraîches la remplacent', async ({ page }) => {
  await simuler(page)
  let finir = () => {}
  let panne = false
  const attente = new Promise<void>((ok) => { finir = ok })
  await page.route('**/api/variables?fresh=true', async (r) => {
    await attente
    return panne ? r.fulfill({ status: 502, json: { error: 'coolify', message: 'Coolify ne répond pas.' } }) : r.fulfill({ json: { ...VARIABLES, stored: 2, variables: [variable('WEB_NOUVELLE', ['web'])] } })
  })
  await page.route('**/api/variables', (r) => r.fulfill({ json: { ...VARIABLES, age: 3600 } }))
  await page.goto('/#/services/variables')
  await expect(page.getByRole('region', { name: 'security', exact: true })).toBeVisible()
  await expect(page.getByRole('status', { name: 'Mise à jour des valeurs' })).toBeVisible()
  finir()
  await expect(page.getByRole('button', { name: /^NOUVELLE/ })).toBeVisible()
  await expect(page.getByRole('status', { name: 'Mise à jour des valeurs' })).toHaveCount(0)
  panne = true
  await page.reload()
  await expect(page.getByText('Valeurs peut-être dépassées')).toBeVisible()
  await expect(page.getByRole('region', { name: 'security', exact: true })).toBeVisible()
})

test('terminal : la frappe part, l’affichage arrive, et la fin se lit', async ({ page }) => {
  await simuler(page)
  let missing: string[] | null = ['TANIERE_SSH_CLE']
  await page.route('**/api/terminal', (r) => r.fulfill({ json: { missing } }))
  const recus: string[] = []
  await page.routeWebSocket('**/api/terminal/session', (ws) => ws.onMessage((m) => {
    recus.push(String(m))
    if (typeof m === 'string') return
    ws.send(Buffer.from(`tapé ${m}`))
    if (String(m) === 'q') ws.send(JSON.stringify({ end: 'La session est terminée.' }))
  }))
  await page.goto('/#/terminal')
  await page.getByRole('button', { name: 'Ouvrir le terminal' }).click()
  await expect(page.getByText('TANIERE_SSH_CLE')).toBeVisible()
  missing = null
  await page.getByRole('button', { name: 'Ouvrir le terminal' }).click()
  await expect.poll(() => recus.some((r) => /^{"cols":\d+,"rows":\d+}$/.test(r))).toBe(true)
  await page.keyboard.press('a')
  await expect(page.locator('.xterm-rows')).toContainText('tapé a')
  await page.keyboard.press('q')
  await expect(page.getByText('La session est terminée.')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Rouvrir le terminal' })).toBeVisible()
})

async function simulerService(page: Page) {
  const recus: unknown[] = []
  let etat = 'running:healthy'
  let prouve = false
  let sauve = false
  await page.route('**/api/deploiement/services', (r) => r.fulfill({ json: { services: [{ uuid: 'u1', kind: 'services', name: 'escale', running: true, status: etat }, { uuid: 'u2', kind: 'services', name: 'aegis', running: false, status: 'exited' }], order: null } }))
  await page.route('**/api/services/services/u1**', (r) => r.fulfill({ json: { name: 'escale', status: etat, own: false, containers: [{ name: 'api', status: etat }, { name: 'photon', status: 'exited' }] } }))
  await page.route('**/api/services/services/u1/**', (r) => {
    const q = r.request()
    const url = new URL(q.url())
    if (q.method() === 'POST') recus.push(q.postDataJSON())
    if (url.pathname.endsWith('/volumes')) return r.fulfill({ json: { copies: 7, storages: [{ id: 's3', name: 'Ailleurs' }], volumes: [
      { id: 'v1', name: 'estompe-data', path: '/data', state: sauve ? 'scheduled' : 'none', runs: [] },
      { id: 'v2', name: 'reglages', path: '/config', state: 'scheduled', runs: [{ id: 'e1', status: 'success', size: 12_000_000, s3: true, started_at: '2026-01-02T03:04:05Z' }] },
      { id: 'v3', name: 'base', path: '/var/lib/postgresql', state: 'database', runs: [] },
    ] } })
    if (url.pathname.endsWith('/volumes/v1')) { sauve = true; recus.push(q.postDataJSON()); return r.fulfill({ status: 204 }) }
    if (url.pathname.endsWith('/journal')) return r.fulfill({ json: { logs: `ligne de ${url.searchParams.get('container')}`, lines: 500 } })
    if (url.pathname.endsWith('/action')) { etat = 'exited'; return r.fulfill({ status: 204 }) }
    if (url.pathname.endsWith('/commande')) return prouve ? r.fulfill({ json: { id: 't1' } }) : r.fulfill({ status: 403, json: { error: 'proof_required', message: 'Confirme.' } })
    return r.fulfill({ json: { state: 'success', output: 'total 0' } })
  })
  return { recus, prouver: () => { prouve = true } }
}

test('services : journal, commande dans un conteneur et arrêt', async ({ page }) => {
  await simuler(page)
  const { recus, prouver } = await simulerService(page)
  prouver()
  await page.goto('/#/services')
  await expect(page.getByRole('link', { name: 'aegis' })).toContainText('Arrêté')
  await page.getByRole('link', { name: 'escale' }).click()
  await expect(page.getByRole('region', { name: 'Journal de api' })).toHaveText('ligne de api')
  await page.getByRole('textbox', { name: 'Commande dans le conteneur' }).fill('ls -la')
  await page.getByRole('button', { name: 'Lancer' }).click()
  await expect(page.getByRole('region', { name: 'Résultat de la commande' })).toHaveText('total 0')
  await page.getByRole('button', { name: 'Arrêter' }).first().click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Arrêter' }).click()
  await expect(page.getByText('Arrêté : pas de journal à lire.')).toBeVisible()
  expect(recus).toEqual([{ container: 'api', command: 'ls -la' }, { action: 'stop', container: '' }])
})

test('services : la fiche montre les variables et le compose du service, et rien des autres', async ({ page }) => {
  const ecrits = await simuler(page)
  await page.route('**/api/services/services/aegis', (r) => r.fulfill({ json: { name: 'aegis', status: 'running', own: false, containers: [] } }))
  await page.goto('/#/services/etat/services/aegis')
  const vues = page.getByRole('navigation', { name: 'Voir de aegis' })
  await vues.getByRole('link', { name: 'Variables' }).click()
  await expect(page.getByRole('region', { name: 'aegis', exact: true }).getByRole('button', { name: /^PORT/ })).toBeVisible()
  await expect(page.getByRole('region')).toHaveCount(1)
  await page.getByRole('button', { name: /^PORT/ }).click()
  await page.getByLabel('Valeur', { exact: true }).fill('9090')
  await page.getByRole('button', { name: 'Enregistrer', exact: true }).click()
  await expect.poll(() => envoye(ecrits)).toEqual({ save_only: true, changes: [{ name: 'AEGIS_PORT', value: '9090', to: ['aegis'], remove: [] }] })
  await vues.getByRole('link', { name: 'Compose' }).click()
  await expect(page.getByText('ghcr.io/exemple/aegis:2')).toBeVisible()
  await expect(page.getByRole('button', { name: /^Enregistrer le compose/ })).toHaveCount(1)
})

test('services : un volume se sauvegarde vers le S3', async ({ page }) => {
  await simuler(page)
  const { recus } = await simulerService(page)
  await page.goto('/#/services/etat/services/u1')
  await expect(page.getByText(/^Copié le 2 janv\. 2026/)).toBeVisible()
  await page.getByRole('button', { name: 'Sauvegarder' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Sauvegarder' }).click()
  await expect(page.getByText('Pas encore de copie.')).toBeVisible()
  expect(recus).toEqual([{ storage: 's3' }])
})

test('services : une commande demande une preuve récente', async ({ page }) => {
  await simuler(page)
  await simulerService(page)
  await page.goto('/#/services/etat/services/u1')
  await page.getByRole('textbox', { name: 'Commande dans le conteneur' }).fill('ls')
  await page.getByRole('button', { name: 'Lancer' }).click()
  await expect(page.getByRole('dialog', { name: 'Confirme que c’est bien toi' })).toBeVisible()
})

const SERVEUR = { uuid: 's1', name: 'localhost', reachable: true, cleanup: { frequency: '0 0 * * *', threshold: 80, always: false, volumes: true, networks: false }, runs: [{ id: 'e1', status: 'success', message: 'Disk usage before: 62%, Disk usage after: 48%.', started_at: '2026-01-02T03:04:05Z' }], proxy: { type: 'TRAEFIK', status: 'running' } }

async function simulerServeur(page: Page) {
  const recus: unknown[] = []
  await page.route('**/api/serveurs**', (r) => r.fulfill({ json: { servers: [SERVEUR] } }))
  await page.route('**/api/serveurs/s1/**', (r) => {
    const q = r.request()
    if (q.method() === 'GET') return r.fulfill({ json: { configuration: 'services:\n  traefik: {}\n', seen: 'v1' } })
    recus.push([q.method(), new URL(q.url()).pathname.split('/s1/')[1], q.postDataJSON()])
    return r.fulfill({ status: 204 })
  })
  return recus
}

test('serveur : ménage réglé puis lancé, proxy changé puis redémarré', async ({ page }) => {
  await simuler(page)
  const recus = await simulerServeur(page)
  await page.goto('/#/machines/serveur')
  await expect(page.getByText('Disque rempli à 62 % avant, 48 % après')).toBeVisible()
  await page.getByText('Supprimer aussi les volumes inutilisés').click()
  await page.getByRole('button', { name: 'Enregistrer' }).click()
  await expect.poll(() => recus.length).toBe(1)
  await page.getByRole('button', { name: 'Faire le ménage' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Faire le ménage' }).click()
  await expect.poll(() => recus.length).toBe(2)
  await page.getByRole('button', { name: 'Voir la configuration' }).click()
  await page.getByRole('textbox', { name: 'Configuration du proxy' }).fill('services: { traefik: { image: a } }')
  await page.getByRole('region', { name: 'Proxy' }).getByRole('button', { name: 'Enregistrer' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Enregistrer' }).click()
  await expect(page.getByText('s’appliquera au redémarrage du proxy.')).toBeVisible()
  await page.getByRole('button', { name: 'Redémarrer' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Redémarrer' }).click()
  await expect.poll(() => recus).toEqual([
    ['PUT', 'menage', { ...SERVEUR.cleanup, frequency: 'daily', volumes: false }], ['POST', 'menage', null],
    ['PUT', 'proxy', { configuration: 'services: { traefik: { image: a } }', seen: 'v1' }], ['POST', 'proxy/redemarrer', null],
  ])
})

test('machines : une panne en tête, pause par le menu, le NAS s’ouvre au toucher', async ({ page }) => {
  await simuler(page)
  const site = (id: number, name: string, p = {}) => ({ id, name, group: 'Web', kind: 'http', target: `https://${name.toLowerCase()}.exemple.fr`, expected_status: null, expected_text: null, interval_s: 60, timeout_s: 10, public: false, active: true, state: 'up', since: null, latency_ms: 42, error: null, checked_at: AT, ...p })
  const recus: unknown[] = []
  await page.route('**/api/vigie/api/monitors', (r) => r.fulfill({ json: [site(1, 'Estompe'), site(2, 'Photon', { state: 'down', latency_ms: null, error: 'connexion impossible : connection refused' })] }))
  await page.route('**/api/vigie/api/monitors/1', (r) => { recus.push(r.request().postDataJSON()); return r.fulfill({ json: site(1, 'Estompe') }) })
  await page.route('**/api/grenier/latest', (r) => r.fulfill({ json: { received_at: AT, age: 20, measurement: { horodatage: AT, pi: { temperatureC: 45, bridage: '0x0', chargeCpu: 0.3, ramUtiliseePct: 20, uptimeS: 86400 }, disques: [], volume: { totalOctets: 4e12, libreOctets: 3e12, erreursBtrfs: 0 }, onduleur: { etat: 'OL', batteriePct: 99, autonomieS: 3600 } } } }))
  await page.route('**/api/grenier/history**', (r) => r.fulfill({ json: { period: '24h', step: 300, points: [] } }))
  await page.goto('/#/machines/surveillances')
  await expect(page.getByRole('status').getByRole('heading', { name: '1 service en panne' })).toBeVisible()
  await expect(page.getByRole('listitem').first()).toContainText('La machine refuse la connexion.')
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([])
  await page.getByRole('button', { name: 'Actions sur Estompe' }).click()
  await page.getByRole('menuitem', { name: 'Mettre en pause' }).click()
  await expect.poll(() => recus).toMatchObject([{ name: 'Estompe', active: false }])
  await page.getByRole('navigation', { name: 'Machines' }).getByRole('link', { name: 'NAS' }).click()
  await page.getByText('Raspberry Pi').click()
  await expect(page.getByText('Mémoire 20 %')).toBeVisible()
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([])
})

test('axe : accueil, personnes, rôles, retours, déploiement, services, variables et terminal', async ({ page }) => {
  await simuler(page)
  await simulerService(page)
  await simulerServeur(page)
  for (const h of ['/', '/#/machines/serveur', '/#/personnes', '/#/personnes/roles', '/#/personnes/retours', '/#/services/deploiement', '/#/services', '/#/services/etat/services/u1', '/#/services/etat/services/u1/variables', '/#/services/composes', '/#/services/variables', '/#/terminal']) {
    await page.goto(h)
    await expect(page.locator('.ad-page')).toBeVisible()
    await page.waitForTimeout(400)
    const { violations } = await new AxeBuilder({ page }).analyze()
    expect(violations.map((v) => `${h} ${v.id} : ${v.nodes.map((n) => n.target).join(' | ')}`)).toEqual([])
  }
})

test('composants : le catalogue s’ouvre et tient dans la page', async ({ page }) => {
  await simuler(page)
  await page.setViewportSize({ width: 1024, height: 700 })
  await page.goto('/#/reglages/composants')
  await expect(page.getByRole('heading', { level: 2, name: 'Segments' })).toBeVisible()
  expect(await page.locator('.ad-page').evaluate((e) => e.scrollWidth - e.clientWidth)).toBe(0)
})
