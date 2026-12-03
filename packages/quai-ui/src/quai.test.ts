import { afterEach, describe, expect, it, vi } from 'vitest'
import {
  adoptes, aImporter, fichierDumpAccepte, imagePostgres, clesHeritables, heritagesDuService, heritiersDeLaCle, operationsHeritage, aUneValeur, bilanImport, choixApercu, choixServiceImport, choixVariableImport, cleBackupValide, contenuCible, corpsCible, corpsConnexion, corpsDestination, corpsNettoyage,
  decisionParDefaut, decisionsImport, decisionVariable, decouperSse, demandeImport, demandeRestauration, detailApercu, detailChangement, detailHistorique, digestCourt, dnsRoute, domainesParService,
  echecsExecution, enActivite, etapeMaj, etatMaj, majEnCours, proxyMaj, type EtatMiseAJour, enPlace, etapes, etatRessourceImport, etatService, filtrerEnregistrements, filtrerServices, formCible, formDestination, groupesVariables, integrite, lienQuaiActif,
  LIENS_QUAI, liensQuai, ligneDestination, lignesDeLaPortee, lignesJournal, lignesPlan, messageResultatDns, modeDns, modesRestauration, nomAction, nomDeploiement, nomPortee, operationRetrait,
  operationsDeLigne, ORGANISATION_VALIDE, origineEnMarche, permissionsQuai, peutAnnuler, peutReveler, peutRevenir, planificationLisible, porteesImport, quaiApi, raisonRegistre, raisonRepliTags,
  raisonVariableImport, remarquesParService, remplacementsNonGeres, resultatDnsDeRoute, resumeBrouillon, resumePlan, resumeServeur, resumeVueSauvegardes, retentionLisible, servicesAssociables,
  servieParDokploy, sourceIp, statutServiceImport, taille, texteChamp, ttlDns, valeurVariableImport, validerCible, validerDestination, versionPrecedente, type Apercu, type ApercuImport, type
  Brouillon, type CibleSauvegarde, type Deploiement, type DestinationSauvegarde, type EnregistrementDns, type EntreeApercu, type Evenement, type Execution, type Instantane, type Ligne, type PlanDns,
  type Portee, type ResumeSauvegardes, type Route, type Service, type ServiceImport, type VariableImport,
} from './quai'
import { SuiviDeploiement } from './quai.svelte'

const service = (s: Partial<Service>): Service => ({ name: 'web', image: 'ghcr.io/plblsfr/web', tag: 'v1', strategy: 'bleu-vert', desired_state: 'running', containers: [{ id: 'a', name: 'quai-web', state: 'running', health: 'healthy', up_to_date: true }], ...s })
const deploiement = (d: Partial<Deploiement>): Deploiement => ({ id: 1, service: 'web', image: 'ghcr.io/plblsfr/web', tag: 'v1', digest: 'sha256:abc', strategy: 'bleu-vert', author: { sub: 's', name: 'Paul' }, rollback_of: null, started_at: '2026-12-01T14:21:00Z', finished_at: null, result: 'running', message: null, switched: false, ...d })
const ev = (seq: number, kind: Evenement['kind'], data: Record<string, unknown>): Evenement => ({ seq, at: '2026-12-01T14:21:04Z', kind, data })
const portee = (p: Partial<Portee>): Portee => ({ scope: 'web', kind: 'service', service_exists: true, variables: 0, secrets: 0, entries: [], inherited: [], ...p })
const ligne = (l: Partial<Ligne>): Ligne => ({ id: 'k:A', cle: 'A', valeur: '1', valeurConnue: true, secret: false, etat: '', herite: false, injection: 'env', ...l })
const entree = (e: Partial<EntreeApercu>): EntreeApercu => ({ line: 1, key: 'A', status: 'new', secret: false, inherited: false, overrides_common: false, ...e })
const svcImport = (s: Partial<ServiceImport>): ServiceImport => ({ name: 'redis', compose_service: 'redis', status: 'new', errors: [], default_decision: 'create', differences: [], definition: null, env_file: false, container: null, variables: { own: [], inherited: [], receives: [] }, desired_state: 'stopped', ...s })
const variable = (v: Partial<VariableImport>): VariableImport => ({ key: 'A', readers: [], secret: false, source: 'env', status: 'new', default_decision: 'skip', ...v })
const apercuImport = (a: Partial<ApercuImport>): ApercuImport => ({ project: 'plbls', prefix: '', docker_available: true, summary: { services: {}, routes: {}, variables: {} }, services: [], routes: [], networks: [], volumes: [], variables: [], warnings: [], notes: [], env: { errors: [], warnings: [], ignored_lines: 0 }, ...a })
const origine = { id: 'o', name: 'plbls-web-1', image: 'ghcr.io/plblsfr/web:v1', state: 'running', health: 'healthy' }
const rec = (r: Partial<EnregistrementDns>): EnregistrementDns => ({ id: 'r1', type: 'A', name: 'app.plbls.fr', content: '203.0.113.7', proxied: false, ttl: 1, comment: null, managed: false, kind: null, services: [], ...r })
const planDns = (p: Partial<PlanDns>): PlanDns => ({ domain: 'app.plbls.fr', zone: { id: 'z1', name: 'plbls.fr' }, records: [], managed: false, proxied: false, plan: [], needs_confirm: false, warnings: [], certificate: 'http-01', ...p })
const route = (r: Partial<Route>): Route => ({ id: 1, domain: 'app.plbls.fr', path_prefix: '/', service: 'web', port: 8080, target: null, ...r })

const destination = (d: Partial<DestinationSauvegarde> = {}): DestinationSauvegarde => ({ configured: true, endpoint: 'https://s3.gra.io.cloud.ovh.net', region: 'gra', bucket: 'plbls-backups', prefix: 'quai', access_key_id: 'AK', key_fingerprint: '0123456789abcdef', storage_size: 1, storage_measured_at: null, updated_at: null, ...d })
const execution = (e: Partial<Execution> = {}): Execution => ({ id: 1, target_id: 1, target: 'pg', kind: 'postgres', trigger: 'scheduled', author: null, started_at: '2026-12-01T03:00:00Z', finished_at: '2026-12-01T03:02:00Z', result: 'succeeded', message: null, snapshot: 's1', total_size: 10, uploaded_size: 2, pruned_snapshots: 0, freed_size: 0, elements: [], ...e })
const instantane = (s: Partial<Instantane> = {}): Instantane => ({ id: 's1', target: 'pg', date: '2026-12-01T03:00:00Z', total_size: 1900000000, uploaded_size: 1000, elements: [{ name: 'estompe', kind: 'postgres', size: 10 }], verification: 'unverified', verified_at: null, verification_message: null, ...s })
const cible = (c: Partial<CibleSauvegarde> = {}): CibleSauvegarde => ({ id: 1, name: 'pg', kind: 'postgres', enabled: true, schedule: '0 3 * * *', retention: { hourly: 0, daily: 7, weekly: 4, monthly: 6 }, postgres: { host: 'postgres-main', port: 5432, network: 'postgres-net', image: 'postgres:17-alpine', user: 'postgres', password: { scope: 'commun', key: 'PGPASS' }, databases: [] }, volumes: [], created_at: '', updated_at: '', next_run_at: null, last_run: null, last_snapshot: null, ...c })
const resumeB = (r: Partial<ResumeSauvegardes> = {}): ResumeSauvegardes => ({ destination: destination(), total_size: 184000000000, snapshots: 12, targets: [], activity: null, verify_schedule: '0 5 * * 0', next_verify_at: null, ...r })

describe('quai : permissions d’affichage', () => {
  it('n’affiche la section qu’avec quai:read, et chaque action selon sa permission', () => {
    expect(permissionsQuai(null)).toEqual({ visible: false, piloter: false, administrer: false })
    expect(permissionsQuai({ read: false, operate: true, admin: true })).toEqual({ visible: false, piloter: false, administrer: false })
    expect(permissionsQuai({ read: true, operate: false, admin: false })).toEqual({ visible: true, piloter: false, administrer: false })
    expect(permissionsQuai({ read: true, operate: true, admin: false })).toEqual({ visible: true, piloter: true, administrer: false })
    expect(permissionsQuai({ read: true, operate: false, admin: true })).toEqual({ visible: true, piloter: false, administrer: true })
  })

  it('ne propose la révélation qu’à un administrateur, pour un secret appliqué et propre à la portée', () => {
    expect(peutReveler(ligne({ secret: true }), true)).toBe(true)
    expect(peutReveler(ligne({ secret: true }), false)).toBe(false)
    expect(peutReveler(ligne({ secret: false }), true)).toBe(false)
    expect(peutReveler(ligne({ secret: true, herite: true }), true)).toBe(false)
    expect(peutReveler(ligne({ secret: true, etat: 'modifie' }), true)).toBe(false)
  })

  it('ne montre l’import depuis Dokploy qu’avec quai:admin', () => {
    expect(liensQuai({ read: true, operate: true, admin: false }).map((l) => l.id)).toEqual([undefined, 'coffre', 'registre', 'dns', 'sondes', 'alertes', 'backups', 'journal', 'mise-a-jour'])
    expect(liensQuai({ read: true, operate: false, admin: true }).map((l) => l.id)).toEqual([undefined, 'coffre', 'registre', 'dns', 'sondes', 'alertes', 'backups', 'journal', 'mise-a-jour', 'import'])
    expect(liensQuai(null).map((l) => l.id)).not.toContain('import')
  })

  it('n’active le lien de la vue d’ensemble que sur elle et sur une fiche de service', () => {
    expect(lienQuaiActif(undefined, undefined)).toBe(true)
    expect(lienQuaiActif(undefined, 'service')).toBe(true)
    expect(lienQuaiActif(undefined, 'service-nouveau')).toBe(true)
    expect(lienQuaiActif(undefined, 'service-modifier')).toBe(true)
    expect(lienQuaiActif('import', 'service-nouveau')).toBe(false)
    expect(lienQuaiActif(undefined, 'coffre')).toBe(false)
    expect(lienQuaiActif('coffre', 'coffre')).toBe(true)
    expect(lienQuaiActif('backups', 'backups')).toBe(true)
    expect(lienQuaiActif(undefined, 'backups')).toBe(false)
    expect(lienQuaiActif('dns', 'dns')).toBe(true)
    expect(lienQuaiActif(undefined, 'dns')).toBe(false)
    expect(lienQuaiActif('registre', 'registre')).toBe(true)
    expect(lienQuaiActif(undefined, 'registre')).toBe(false)
    expect(LIENS_QUAI.map((l) => l.id)).toEqual([undefined, 'coffre', 'registre', 'dns', 'sondes', 'alertes', 'backups', 'journal', 'mise-a-jour', 'import'])
  })
})

describe('quai : registre', () => {
  it('abrège un digest et nomme les actions du registre', () => {
    expect(digestCourt('sha256:0123456789abcdef0123')).toBe('0123456789ab')
    expect(digestCourt(null)).toBe('')
    expect(nomAction('registry.update')).toBe('Registre connecté')
    expect(nomAction('images.prune')).toBe('Images nettoyées')
    expect(nomAction('alert.silence.create')).toBe('Mise en silence')
  })

  it('explique le repli sur la saisie libre selon le code d’erreur', () => {
    expect(raisonRepliTags({ status: 409, code: 'registry_not_configured' })).toBe('Aucun registre connecté : saisir le tag.')
    expect(raisonRepliTags({ status: 409, code: 'not_registry_image' })).toBe('L’image n’est pas sur le registre connecté : saisir le tag.')
    expect(raisonRepliTags({ status: 502, code: 'github_unavailable' })).toBe('GitHub est injoignable : saisir le tag.')
    expect(raisonRepliTags({ status: 422, code: 'registry_refused' })).toBe('GitHub refuse le jeton du registre : saisir le tag.')
    expect(raisonRepliTags(new Error('réseau'))).toBe('La liste des tags est indisponible : saisir le tag.')
    expect(raisonRegistre(null, 'défaut')).toBe('défaut')
  })

  it('valide l’organisation et n’envoie que les champs remplis', () => {
    expect(ORGANISATION_VALIDE.test('Plblsfr')).toBe(true)
    expect(ORGANISATION_VALIDE.test('mon-org-2')).toBe(true)
    expect(ORGANISATION_VALIDE.test('mon_org')).toBe(false)
    expect(ORGANISATION_VALIDE.test('a'.repeat(40))).toBe(false)
    expect(corpsConnexion(' ghp_x ', ' Plblsfr ')).toEqual({ token: 'ghp_x', organization: 'Plblsfr' })
    expect(corpsConnexion('ghp_x', '  ')).toEqual({ token: 'ghp_x' })
    expect(corpsNettoyage(null, true)).toEqual({ dry_run: true })
    expect(corpsNettoyage(5, false)).toEqual({ keep: 5, dry_run: false })
  })

  it('ne propose d’associer une image qu’aux services qui ne l’ont pas déjà', () => {
    const img = { name: 'web', image: 'ghcr.io/plblsfr/web', updated_at: '', services: ['web'] }
    expect(servicesAssociables(img, ['web', 'api', 'redis'])).toEqual(['api', 'redis'])
  })
})

describe('quai : vue d’ensemble', () => {
  it('résume l’état d’un service par son pire écart, puis ses conteneurs', () => {
    expect(etatService(service({}), [])).toEqual({ label: 'En bonne santé', tone: 'ok' })
    expect(etatService(service({ containers: null }), []).label).toBe('Inconnu')
    expect(etatService(service({ desired_state: 'stopped', containers: [] }), [])).toEqual({ label: 'Arrêté', tone: '' })
    expect(etatService(service({ containers: [{ id: 'a', name: 'x', state: 'running', health: 'starting', up_to_date: true }] }), []).tone).toBe('att')
    const ecarts = [{ kind: 'outdated' as const, service: 'web', container: null, message: 'm' }, { kind: 'unhealthy' as const, service: 'web', container: null, message: 'n' }, { kind: 'missing' as const, service: 'autre', container: null, message: 'o' }]
    expect(etatService(service({}), ecarts)).toEqual({ label: 'Santé en échec', tone: 'dgr' })
  })

  it('n’annonce « Tout tourne » que sans écart et avec tous les services sains', () => {
    expect(resumeServeur({ services: [service({}), service({ name: 'redis' })], docker_available: true }, null)).toEqual({ titre: 'Tout tourne.', detail: '2 services sur 2 en bonne santé · aucun écart', tone: 'ok' })
    const recon = { checked_at: '', services: 2, managed_containers: 2, ignored_containers: 0, drifts: [{ kind: 'stopped' as const, service: 'redis', container: null, message: 'arrêté' }] }
    expect(resumeServeur({ services: [service({}), service({ name: 'redis' })], docker_available: true }, recon)).toEqual({ titre: '1 point à traiter.', detail: '1 service sur 2 en bonne santé · 1 écart en cours', tone: 'dgr' })
    expect(resumeServeur({ services: [], docker_available: false }, null).titre).toBe('Docker injoignable.')
  })

  it('distingue un service encore servi par Dokploy, sans le compter comme un point à traiter', () => {
    const dokploy = service({ name: 'redis', desired_state: 'stopped', containers: [], legacy_containers: [origine] })
    const legacy = [{ kind: 'legacy_running' as const, service: 'redis', container: 'plbls-redis-1', message: 'servi par Dokploy' }]
    expect(origineEnMarche(dokploy)).toBe(true)
    expect(servieParDokploy(dokploy)).toBe(true)
    expect(etatService(dokploy, legacy)).toEqual({ label: 'Servi par Dokploy', tone: 'info' })
    expect(servieParDokploy(service({ legacy_containers: [origine] }))).toBe(false)
    expect(etatService(service({ name: 'redis', legacy_containers: [origine] }), legacy)).toEqual({ label: 'Dokploy tourne aussi', tone: 'att' })
    expect(origineEnMarche(service({ legacy_containers: [{ ...origine, state: 'exited' }] }))).toBe(false)
    const recon = { checked_at: '', services: 2, managed_containers: 1, ignored_containers: 0, legacy_containers: 1, drifts: legacy }
    expect(resumeServeur({ services: [service({}), dokploy], docker_available: true }, recon)).toEqual({ titre: 'Tout tourne.', detail: '1 service sur 2 en bonne santé · 1 servi par Dokploy · aucun écart', tone: 'ok' })
  })

  it('libelle les volumes et réseaux adoptés tant qu’ils ne sont pas libérés', () => {
    const par = { sub: 's', name: 'Paul' }
    expect([...adoptes([{ name: 'plbls_redis-data', adopted: { at: 'x', by: par, released_at: null } }, { name: 'libre', adopted: { at: 'x', by: par, released_at: 'y' } }, { name: 'quai', adopted: null }])]).toEqual(['plbls_redis-data'])
  })

  it('filtre par nom, image ou domaine', () => {
    const domaines = domainesParService([{ id: 1, domain: 'estompe.plbls.fr', path_prefix: '', service: 'web', port: 8080, target: null }, { id: 2, domain: 'estompe.plbls.fr', path_prefix: '/api', service: 'api', port: 8080, target: null }])
    expect(domaines.get('api')).toEqual(['estompe.plbls.fr/api'])
    const liste = [service({}), service({ name: 'api', image: 'ghcr.io/plblsfr/estompe' }), service({ name: 'redis', image: 'redis' })]
    expect(filtrerServices(liste, domaines, 'estompe').map((s) => s.name)).toEqual(['web', 'api'])
    expect(filtrerServices(liste, domaines, 'REDIS').map((s) => s.name)).toEqual(['redis'])
    expect(filtrerServices(liste, domaines, '  ')).toHaveLength(3)
  })
})

describe('quai : déploiements', () => {
  it('suit les étapes du bleu-vert d’après les évènements', () => {
    const evs = [ev(1, 'step', { step: 'pull', status: 'started', message: 'img:v2' }), ev(2, 'step', { step: 'pull', status: 'done', message: 'digest sha256:1' }), ev(3, 'step', { step: 'create', status: 'done', message: 'quai-web-vert démarré' }), ev(4, 'step', { step: 'health', status: 'started', message: 'attente' }), ev(5, 'health', { attempt: 1, ok: true }), ev(6, 'health', { attempt: 2, ok: false })]
    const e = etapes(deploiement({}), evs, 45)
    expect(e.map((x) => [x.id, x.statut])).toEqual([['pull', 'fait'], ['create', 'fait'], ['health', 'cours'], ['switch', 'attente'], ['drain', 'attente'], ['stop_old', 'attente']])
    expect(e[0].detail).toBe('digest sha256:1')
    expect(e[2].detail).toBe('2 contrôles, 1 réussi')
    expect(e[4].detail).toBe('Ancienne, 45 s max')
  })

  it('range les étapes d’une reprise et libelle le conteneur Dokploy', () => {
    const bv = etapes(deploiement({ kind: 'takeover' }), [ev(1, 'step', { step: 'stop_origin', status: 'done', message: 'conteneur d’origine arrêté' })])
    expect(bv.map((x) => x.id)).toEqual(['pull', 'create', 'health', 'switch', 'stop_origin'])
    expect(bv[4]).toMatchObject({ nom: 'Conteneur Dokploy', statut: 'fait', detail: 'conteneur d’origine arrêté' })
    expect(etapes(deploiement({ kind: 'takeover', strategy: 'recreation' }), []).map((x) => [x.id, x.detail])).toEqual([['pull', 'Pull par digest'], ['stop_origin', 'Arrêté, gardé'], ['create', 'Nouveau conteneur'], ['health', 'Contrôles de santé'], ['switch', 'Bascule du proxy']])
    expect(nomDeploiement(deploiement({ kind: 'takeover' }))).toBe('Reprise')
    expect(nomDeploiement(deploiement({ rollback_of: 3 }))).toBe('Retour arrière')
    expect(nomDeploiement(deploiement({ kind: 'deployment' }))).toBe('Déploiement')
    expect(detailHistorique(deploiement({ result: 'running' }))).toBe('en cours · Paul')
    expect(nomAction('service.takeover')).toBe('Reprise')
    expect(nomAction('import.compose')).toBe('Import Compose')
  })

  it('range la recréation dans son ordre et ajoute les étapes imprévues', () => {
    const e = etapes(deploiement({ strategy: 'recreation' }), [ev(1, 'step', { step: 'restore', status: 'done', message: 'ancien redémarré' })])
    expect(e.map((x) => x.id)).toEqual(['pull', 'stop_old', 'create', 'health', 'restore'])
    expect(e[4]).toMatchObject({ nom: 'Restauration', statut: 'fait', n: 5 })
  })

  it('rédige le journal avec un ton par ligne', () => {
    const l = lignesJournal([ev(1, 'step', { step: 'health', status: 'failed', message: 'délai dépassé' }), ev(2, 'health', { attempt: 3, ok: false, message: 'HTTP 503' }), ev(3, 'log', { line: 'nginx: ready' }), ev(4, 'result', { result: 'succeeded', message: null })])
    expect(l.map((x) => [x.texte, x.tone])).toEqual([['Santé · délai dépassé', 'dgr'], ['santé (essai 3) · en échec · HTTP 503', 'att'], ['nginx: ready', ''], ['Réussi', 'ok']])
  })

  it('trouve la version précédente, celle en place, et ce qui peut être annulé ou repris', () => {
    const h = [deploiement({ id: 4, tag: 'v4' }), deploiement({ id: 3, tag: 'v3', result: 'failed' }), deploiement({ id: 2, tag: 'v2', result: 'succeeded' }), deploiement({ id: 1, tag: 'v1', result: 'succeeded' })]
    expect(versionPrecedente(h, h[0])).toBe('v2')
    expect(versionPrecedente(h, h[3])).toBeNull()
    expect(enPlace(h)).toBe(2)
    expect(peutRevenir(h[3], 2)).toBe(true)
    expect(peutRevenir(h[2], 2)).toBe(false)
    expect(peutRevenir(h[1], 2)).toBe(false)
    expect(peutAnnuler(h[0])).toBe(true)
    expect(peutAnnuler(deploiement({ switched: true }))).toBe(false)
  })

  it('découpe un flux SSE, morceau par morceau', () => {
    const a = decouperSse('id: 1\nevent: step\ndata: {"seq":1}\n\n: commentaire\n\nevent: lo')
    expect(a.messages).toEqual([{ event: 'step', data: '{"seq":1}', id: '1' }])
    expect(a.reste).toBe('event: lo')
    const b = decouperSse(`${a.reste}g\r\ndata: a\r\ndata: b\r\n\r\n`)
    expect(b.messages).toEqual([{ event: 'log', data: 'a\nb' }])
    expect(b.reste).toBe('')
  })

  it('suit un déploiement en direct jusqu’à event: end, sans doublon', async () => {
    const texte = ['id: 1\nevent: step\ndata: {"seq":1,"at":"2026-12-01T14:21:04Z","kind":"step","data":{"step":"pull","status":"started"}}\n\n', 'id: 1\nevent: step\ndata: {"seq":1,"at":"2026-12-01T14:21:04Z","kind":"step","data":{"step":"pull","status":"started"}}\n\nevent: e', `nd\ndata: {"deployment":${JSON.stringify(deploiement({ result: 'succeeded' }))}}\n\n`]
    const encodeur = new TextEncoder()
    let signal: AbortSignal | undefined
    const suivi = new SuiviDeploiement(async (_s, _id, sig) => {
      signal = sig
      return new ReadableStream<Uint8Array>({ start(c) { for (const t of texte) c.enqueue(encodeur.encode(t)); c.close() } })
    })
    await suivi.suivre('web', 1)
    expect(suivi.evenements.map((e) => e.seq)).toEqual([1])
    expect(suivi.fin?.result).toBe('succeeded')
    expect(suivi.coupe).toBe('')
    expect(suivi.enCours).toBe(false)
    expect(signal?.aborted).toBe(false)
  })

  it('signale un flux coupé avant la fin', async () => {
    const suivi = new SuiviDeploiement(async () => new ReadableStream<Uint8Array>({ start(c) { c.close() } }))
    await suivi.suivre('web', 1)
    expect(suivi.fin).toBeNull()
    expect(suivi.coupe).toMatch(/interrompu/)
  })
})

describe('quai : brouillon du coffre', () => {
  const p = portee({
    entries: [
      { key: 'RUST_LOG', value: 'info', secret: false, injection: 'env', description: '' },
      { key: 'API_KEY', value: null, secret: true, injection: 'env', description: '' },
      { key: 'VIEUX', value: 'x', secret: false, injection: 'env', description: '' },
      { key: 'AVANT', value: 'y', secret: false, injection: 'env', description: '' },
    ],
    inherited: [{ key: 'REDIS_PASSWORD', from: 'commun', available: true, overridden: false, secret: true, value: null, injection: 'env', description: '' }, { key: 'RUST_LOG', from: 'commun', available: true, overridden: true, secret: false, value: 'warn', injection: 'env', description: '' }],
  })

  it('applique les changements du brouillon aux lignes de la portée', () => {
    const l = lignesDeLaPortee(p, [
      { key: 'RUST_LOG', change: 'modified', secret: false, fields: ['value'], value: 'debug', previous_value: 'info' },
      { key: 'API_KEY', change: 'modified', secret: true, fields: ['value'] },
      { key: 'VIEUX', change: 'deleted', secret: false },
      { key: 'APRES', change: 'renamed', previous_key: 'AVANT', secret: false },
      { key: 'NOUVEAU', change: 'added', secret: true },
      { key: 'REDIS_PASSWORD', change: 'uninherited', secret: true },
    ])
    expect(l.map((x) => [x.cle, x.etat, x.valeur, x.valeurConnue, x.herite])).toEqual([
      ['RUST_LOG', 'modifie', 'debug', true, false],
      ['API_KEY', 'modifie', '', false, false],
      ['VIEUX', 'supprime', 'x', true, false],
      ['APRES', 'renomme', 'y', true, false],
      ['NOUVEAU', 'nouveau', '', false, false],
      ['REDIS_PASSWORD', 'supprime', '', false, true],
    ])
  })

  it('traduit une ligne éditée en opérations, sans lire ni réécrire un secret inchangé', () => {
    const base = lignesDeLaPortee(p, [])
    const [rust, cle] = base
    expect(operationsDeLigne('web', null, { cle: 'NOUVELLE', valeur: 'v', secret: false, valeurSaisie: true })).toEqual([{ op: 'set', scope: 'web', key: 'NOUVELLE', value: 'v', secret: false }])
    expect(operationsDeLigne('web', null, { cle: '1MAUVAISE', valeur: 'v', secret: false, valeurSaisie: true })).toEqual([])
    expect(operationsDeLigne('web', rust, { cle: 'RUST_LOG', valeur: 'info', secret: false, valeurSaisie: true })).toEqual([])
    expect(operationsDeLigne('web', rust, { cle: 'LOG', valeur: 'debug', secret: true, valeurSaisie: true })).toEqual([
      { op: 'rename', scope: 'web', key: 'RUST_LOG', new_key: 'LOG' },
      { op: 'set', scope: 'web', key: 'LOG', value: 'debug' },
      { op: 'set_secret', scope: 'web', key: 'LOG', secret: true },
    ])
    expect(operationsDeLigne('web', cle, { cle: 'API_KEY', valeur: '', secret: true, valeurSaisie: true })).toEqual([])
    expect(operationsDeLigne('web', cle, { cle: 'API_KEY', valeur: 'neuf', secret: true, valeurSaisie: true })).toEqual([{ op: 'set', scope: 'web', key: 'API_KEY', value: 'neuf' }])
    expect(operationsDeLigne('web', cle, { cle: 'API_KEY', valeur: '', secret: false, valeurSaisie: false })).toEqual([{ op: 'set_secret', scope: 'web', key: 'API_KEY', secret: false }])
    expect(operationsDeLigne('web', base.at(-1)!, { cle: 'X', valeur: 'y', secret: false, valeurSaisie: true })).toEqual([])
  })

  it('retire une clé propre, cesse d’hériter d’une clé commune', () => {
    const l = lignesDeLaPortee(p, [])
    expect(operationRetrait('web', l[0])).toEqual({ op: 'delete', scope: 'web', key: 'RUST_LOG' })
    expect(operationRetrait('web', l.at(-1)!)).toEqual({ op: 'uninherit', scope: 'web', key: 'REDIS_PASSWORD' })
    expect(operationRetrait('web', { ...l[0], etat: 'supprime' })).toBeNull()
  })

  it('propose les clés communes dont le service n’hérite pas encore, y compris celles du brouillon', () => {
    const commun = portee({
      scope: 'commun', kind: 'common',
      entries: [
        { key: 'REDIS_PASSWORD', value: null, secret: true, injection: 'env', description: '', inherited_by: ['web'] },
        { key: 'RUST_LOG', value: 'warn', secret: false, injection: 'env', description: '', inherited_by: ['web'] },
        { key: 'KEYCLOAK_ISSUER', value: 'https://id', secret: false, injection: 'env', description: '', inherited_by: [] },
        { key: 'ANCIEN', value: 'x', secret: false, injection: 'env', description: '', inherited_by: [] },
      ],
    })
    const lc = lignesDeLaPortee(commun, [{ key: 'ANCIEN', change: 'deleted', secret: false }, { key: 'NOUVELLE', change: 'added', secret: true }])
    const h = heritagesDuService(p, [{ key: 'REDIS_PASSWORD', change: 'uninherited', secret: true }, { key: 'KEYCLOAK_ISSUER', change: 'inherited', secret: false }])
    expect([...h].sort()).toEqual(['KEYCLOAK_ISSUER', 'RUST_LOG'])
    expect(clesHeritables(lc, h, lignesDeLaPortee(p, []))).toEqual([
      { cle: 'NOUVELLE', valeur: '', secret: true, surchargee: false },
      { cle: 'REDIS_PASSWORD', valeur: '', secret: true, surchargee: false },
    ])
    expect(clesHeritables(lc, new Set(), lignesDeLaPortee(p, [])).find((c) => c.cle === 'RUST_LOG')).toEqual({ cle: 'RUST_LOG', valeur: 'warn', secret: false, surchargee: true })
  })

  it('choisit les services qui héritent d’une clé commune, brouillon compris', () => {
    const entree = { key: 'REDIS_PASSWORD', value: null, secret: true, injection: 'env' as const, description: '', inherited_by: ['web', 'api'] }
    const b: Brouillon = { operations: [], changes: 2, services: [], errors: [], scopes: [{ scope: 'api', changes: [{ key: 'REDIS_PASSWORD', change: 'uninherited', secret: true }] }, { scope: 'aegis', changes: [{ key: 'REDIS_PASSWORD', change: 'inherited', secret: true }, { key: 'AUTRE', change: 'inherited', secret: false }] }] }
    const avant = heritiersDeLaCle('REDIS_PASSWORD', entree, b)
    expect([...avant].sort()).toEqual(['aegis', 'web'])
    expect([...heritiersDeLaCle('NOUVELLE', undefined, null)]).toEqual([])
    expect(operationsHeritage('REDIS_PASSWORD', avant, new Set(['web', 'sablier', 'regie']))).toEqual([
      { op: 'inherit', scope: 'regie', key: 'REDIS_PASSWORD' },
      { op: 'inherit', scope: 'sablier', key: 'REDIS_PASSWORD' },
      { op: 'uninherit', scope: 'aegis', key: 'REDIS_PASSWORD' },
    ])
    expect(operationsHeritage('X', avant, avant)).toEqual([])
  })

  it('résume le brouillon et décrit chaque changement sans valeur secrète', () => {
    const b: Brouillon = { operations: [], changes: 4, services: ['web'], errors: [], scopes: [{ scope: 'web', changes: [{ key: 'A', change: 'added', secret: false, value: '1' }, { key: 'B', change: 'modified', secret: true, fields: ['value'] }, { key: 'C', change: 'renamed', previous_key: 'D', secret: false }] }, { scope: 'commun', changes: [{ key: 'E', change: 'modified', secret: true, was_secret: false, fields: ['secret'] }] }] }
    expect(resumeBrouillon(b)).toEqual({ texte: '4 changements dans 2 portées', portees: 'web (3), Communs (1)' })
    expect(resumeBrouillon(null).texte).toBe('')
    expect(b.scopes[0].changes.map(detailChangement)).toEqual(['1', 'valeur secrète', 'D → C'])
    expect(detailChangement(b.scopes[1].changes[0])).toBe('devient secret')
    expect(detailChangement({ key: 'R', change: 'modified', secret: false, fields: ['value'], value: 'b', previous_value: 'a' })).toBe('a → b')
    expect(nomPortee('commun')).toBe('Communs')
  })
})

describe('quai : aperçu d’un collage .env', () => {
  it('décrit chaque statut comme la maquette', () => {
    expect(detailApercu(entree({ status: 'changed', value: 'info,estompe=debug', previous_value: 'info' }))).toBe('info → info,estompe=debug')
    expect(detailApercu(entree({ status: 'new', secret: true, secret_detected: '_KEY' }))).toBe('Secret détecté (_KEY)')
    expect(detailApercu(entree({ status: 'new' }))).toBe('Variable')
    expect(detailApercu(entree({ status: 'same', inherited: true }))).toBe('Déjà dans Communs, ignoré')
    expect(detailApercu(entree({ status: 'to_decide', reason: 'reference' }))).toMatch(/^Référence Vault/)
    expect(detailApercu(entree({ status: 'changed', secret: true }))).toBe('Valeur secrète remplacée')
  })

  it('propose les décisions selon le cas et compte ce qui sera ajouté au brouillon', () => {
    const ref = entree({ key: 'LK', status: 'to_decide', reason: 'reference', default_decision: 'skip' })
    const dup = entree({ key: 'DB', status: 'to_decide', reason: 'common_duplicate' })
    expect(choixApercu(ref).map((c) => c.value)).toEqual(['skip', 'import'])
    expect(choixApercu(dup).map((c) => c.value)).toEqual(['inherit', 'import', 'skip'])
    expect(choixApercu(entree({}))).toEqual([])
    expect(decisionParDefaut(dup)).toBe('inherit')
    const a: Apercu = { scope: 'web', summary: { new: 1, changed: 1, same: 1, to_decide: 2 }, entries: [entree({ key: 'N' }), entree({ key: 'C', status: 'changed' }), entree({ key: 'S', status: 'same' }), ref, dup], errors: [], warnings: [], ignored_lines: 1 }
    expect(aImporter(a, {})).toBe(3)
    expect(aImporter(a, { LK: 'import', DB: 'skip' })).toBe(3)
    expect(aImporter(a, { DB: 'skip' })).toBe(2)
    expect(aImporter(null, {})).toBe(0)
  })
})

describe('quai : import depuis Dokploy', () => {
  const a = apercuImport({
    services: [svcImport({}), svcImport({ name: 'web', compose_service: 'web', status: 'different', default_decision: 'skip' }), svcImport({ name: 'aegis', status: 'same', default_decision: 'skip' }), svcImport({ name: 'bad_name', status: 'error', default_decision: 'skip', errors: ['nom invalide'] })],
    routes: [{ domain: 'estompe.plbls.fr', path_prefix: '', service: 'web', port: 8080, source: 'container', router: 'web-websecure', status: 'new' }, { domain: 'cache.plbls.fr', path_prefix: '', service: 'redis', port: 6379, source: 'compose', router: 'r', status: 'new' }, { domain: 'x.plbls.fr', path_prefix: '', service: 'web', port: 80, source: 'compose', router: 'x', status: 'conflict', existing: { id: 1, service: 'autre', port: 80 } }],
    variables: [
      variable({ key: 'REDIS_PASSWORD', scope: 'commun', readers: ['redis', 'web'], secret: true, status: 'new', default_decision: 'commun', inherit: ['redis', 'web'] }),
      variable({ key: 'REDIS_MAXMEMORY', scope: 'redis', readers: ['redis'], status: 'new', value: '256mb', default_decision: 'redis' }),
      variable({ key: 'RUST_LOG', scope: 'web', readers: ['web'], status: 'same', value: 'info', default_decision: 'skip' }),
      variable({ key: 'LIVEKIT_KEY', status: 'to_decide', reason: 'reference', source: 'env', secret: true, default_decision: 'skip' }),
      variable({ key: 'MYSTERE', status: 'to_decide', reason: 'unknown', candidates: ['web', 'aegis'], value: 'x', default_decision: 'skip' }),
      variable({ key: 'GATEWAY_TAG', status: 'ignored', reason: 'compose_only', value: 'latest', default_decision: 'skip' }),
    ],
  })

  it('construit la demande depuis la saisie, sans .env vide', () => {
    expect(demandeImport({ compose: 'services: {}', projet: ' plbls ', prefixe: '', env: '  ', conteneurs: true })).toEqual({ compose: 'services: {}', project: 'plbls', from_containers: true, prefix: '' })
    expect(demandeImport({ compose: 'c', projet: '', prefixe: 'infra-', env: 'A=1', conteneurs: false })).toEqual({ compose: 'c', project: undefined, env: 'A=1', from_containers: false, prefix: 'infra-' })
  })

  it('propose les décisions de service selon le statut', () => {
    expect(a.services.map((s) => choixServiceImport(s).map((c) => c.value))).toEqual([['create', 'skip'], ['skip', 'update'], ['skip'], ['skip']])
    expect(a.services.map((s) => statutServiceImport(s).label)).toEqual(['Nouveau', 'Différent', 'Identique', 'En erreur'])
  })

  it('regroupe les variables par portée proposée : Communs, services, sans portée, ignorées', () => {
    expect(groupesVariables(a.variables).map((g) => [g.titre, g.variables.map((v) => v.key)])).toEqual([
      ['Communs', ['REDIS_PASSWORD']], ['redis', ['REDIS_MAXMEMORY']], ['web', ['RUST_LOG']], ['Sans portée proposée', ['LIVEKIT_KEY', 'MYSTERE']], ['Ignorées', ['GATEWAY_TAG']],
    ])
  })

  it('n’offre une portée qu’à une variable qui a une valeur, et ne montre jamais de valeur secrète', () => {
    const portees = porteesImport(a, ['aegis', 'web'], {})
    expect(portees).toEqual(['commun', 'aegis', 'redis', 'web'])
    expect(porteesImport(a, ['aegis', 'web'], { redis: 'skip' })).toEqual(['commun', 'aegis', 'web'])
    const [secret, , , reference, inconnue] = a.variables
    expect(choixVariableImport(reference, portees)).toEqual([{ value: 'skip', label: 'Ignorer' }])
    expect(aUneValeur(reference)).toBe(false)
    expect(choixVariableImport(secret, portees)[0]).toEqual({ value: 'commun', label: 'Communs (proposée)' })
    expect(choixVariableImport(inconnue, portees).map((c) => c.value)).toEqual(['commun', 'aegis', 'redis', 'web', 'skip'])
    expect(valeurVariableImport(secret)).toBe('valeur secrète · du .env')
    expect(valeurVariableImport({ ...secret, value: 'fuite' })).not.toContain('fuite')
    expect(valeurVariableImport(variable({ value: 'a', source: 'containers', differs: true }))).toBe('a · des conteneurs · diffère du conteneur')
    expect(raisonVariableImport(inconnue)).toBe('Aucun service connu ne la lit ; candidats : web, aegis')
    expect(raisonVariableImport(reference)).toMatch(/^Référence Vault/)
  })

  it('retombe sur Ignorer quand le service proposé n’est plus importé', () => {
    const maxmemory = a.variables[1]
    expect(decisionVariable(maxmemory, {}, porteesImport(a, [], {}))).toBe('redis')
    expect(decisionVariable(maxmemory, {}, porteesImport(a, [], { redis: 'skip' }))).toBe('skip')
    expect(decisionVariable(maxmemory, { REDIS_MAXMEMORY: 'commun' }, [])).toBe('commun')
  })

  it('n’envoie que les décisions de variable qui changent le défaut, et toutes celles des services', () => {
    expect(decisionsImport(a, { web: 'update' }, { REDIS_PASSWORD: 'commun', MYSTERE: 'web', RUST_LOG: 'skip' })).toEqual({
      services: { redis: 'create', web: 'update', aegis: 'skip', bad_name: 'skip' },
      variables: { MYSTERE: 'web' },
    })
  })

  it('fait le bilan de l’application et bloque sur un .env illisible', () => {
    expect(bilanImport(a, {}, {}, ['aegis', 'web'])).toEqual({ creer: 1, remplacer: 0, routes: 2, variables: 2, bloque: '' })
    expect(bilanImport(a, { redis: 'skip', web: 'update' }, { MYSTERE: 'aegis' }, ['aegis', 'web'])).toEqual({ creer: 0, remplacer: 1, routes: 1, variables: 2, bloque: '' })
    expect(bilanImport({ ...a, env: { errors: [{ line: 3, message: 'guillemet non fermé' }], warnings: [], ignored_lines: 0 } }, {}, {}).bloque).toBe('.env : ligne 3, guillemet non fermé')
    expect(bilanImport(null, {}, {}).creer).toBe(0)
  })

  it('décrit les réseaux et volumes, les écarts et les avertissements', () => {
    expect(etatRessourceImport({ name: 'redis', docker_name: 'plbls_redis', external: false, internal: true, services: ['redis'], exists: true })).toEqual({ label: 'Existant, adopté', tone: 'info' })
    expect(etatRessourceImport({ name: 'm', docker_name: 'medias', external: true, services: [], exists: false }).tone).toBe('att')
    expect(etatRessourceImport({ name: 'd', docker_name: 'plbls_d', external: false, services: [], exists: null }).label).toBe('Docker injoignable')
    expect(texteChamp({ a: 1 })).toBe('{"a":1}')
    expect(texteChamp(null)).toBe('—')
    expect(texteChamp('x'.repeat(200))).toHaveLength(160)
    expect(remarquesParService([{ service: 'web', field: 'expose', message: 'ignoré' }, { message: 'note' }, { service: 'aegis', message: 'm' }]).map(([s, l]) => [s, l.length])).toEqual([['', 1], ['aegis', 1], ['web', 1]])
  })
})

describe('quai : backups', () => {
  it('rend la planification lisible en français, sinon le cron brut', () => {
    expect(planificationLisible('0 3 * * *')).toBe('Tous les jours à 03:00')
    expect(planificationLisible(' 30  3 * * * ')).toBe('Tous les jours à 03:30')
    expect(planificationLisible('0 * * * *')).toBe('Toutes les heures')
    expect(planificationLisible('15 * * * *')).toBe('Toutes les heures, à la minute 15')
    expect(planificationLisible('*/15 * * * *')).toBe('Toutes les 15 minutes')
    expect(planificationLisible('0 */6 * * *')).toBe('Toutes les 6 heures')
    expect(planificationLisible('0 5 * * 0')).toBe('Tous les dimanches à 05:00')
    expect(planificationLisible('0 5 * * 7')).toBe('Tous les dimanches à 05:00')
    expect(planificationLisible('0 5 * * mon')).toBe('Tous les lundis à 05:00')
    expect(planificationLisible('0 22 * * 1-5')).toBe('Du lundi au vendredi à 22:00')
    expect(planificationLisible('0 4 1 * *')).toBe('Le 1er de chaque mois à 04:00')
    expect(planificationLisible('0 4 15 * *')).toBe('Le 15 de chaque mois à 04:00')
    expect(planificationLisible('0 4 1 1 *')).toBe('0 4 1 1 *')
    expect(planificationLisible('0 3,15 * * *')).toBe('0 3,15 * * *')
    expect(planificationLisible('0 3 * *')).toBe('0 3 * *')
    expect(planificationLisible(null)).toBe('Lancement manuel seulement')
    expect(planificationLisible('  ')).toBe('Lancement manuel seulement')
  })

  it('rend la rétention lisible, avec le singulier', () => {
    expect(retentionLisible({ hourly: 0, daily: 7, weekly: 4, monthly: 6 })).toBe('7 quotidiens · 4 hebdomadaires · 6 mensuels')
    expect(retentionLisible({ hourly: 48, daily: 30, weekly: 0, monthly: 0 })).toBe('48 horaires · 30 quotidiens')
    expect(retentionLisible({ hourly: 1, daily: 1, weekly: 1, monthly: 1 })).toBe('1 horaire · 1 quotidien · 1 hebdomadaire · 1 mensuel')
    expect(retentionLisible({ hourly: 0, daily: 0, weekly: 0, monthly: 0 })).toBe('Dernier instantané seulement')
  })

  it('écrit les tailles en unités décimales, à la française', () => {
    expect(taille(0)).toBe('0 o')
    expect(taille(999)).toBe('999 o')
    expect(taille(4200000)).toBe('4,2 Mo')
    expect(taille(1900000000)).toBe('1,9 Go')
    expect(taille(184000000000)).toBe('184 Go')
    expect(taille(999960)).toBe('1 Mo')
    expect(taille(null)).toBe('—')
    expect(taille(-1)).toBe('—')
  })

  it('décrit la destination, les cibles et les échecs par élément', () => {
    expect(ligneDestination(destination(), 184000000000)).toBe('Chiffrés avant l’envoi · s3.gra.io.cloud.ovh.net, bucket plbls-backups (gra) · 184 Go au total')
    expect(ligneDestination(destination(), null)).toBe('Chiffrés avant l’envoi · s3.gra.io.cloud.ovh.net, bucket plbls-backups (gra)')
    expect(ligneDestination(destination({ configured: false }), null)).toContain('Aucune destination')
    expect(contenuCible(cible())).toBe('pg_dump de toutes les bases de postgres-main')
    expect(contenuCible(cible({ kind: 'volumes', postgres: null, volumes: [{ name: 'cdn-data', pause: true }, { name: 'media', pause: false }] }))).toBe('2 volumes : cdn-data (pause), media')
    const echec = execution({ result: 'failed', message: '1 élément en échec', elements: [
      { name: 'cdn-data', kind: 'volume', result: 'failed', size: null, uploaded_size: null, new_chunks: null, reused_chunks: null, duration_ms: 10, message: 'délai dépassé' },
      { name: 'media', kind: 'volume', result: 'succeeded', size: 1, uploaded_size: 1, new_chunks: 1, reused_chunks: 0, duration_ms: 10, message: null },
    ] })
    expect(echecsExecution(echec)).toEqual(['cdn-data : délai dépassé'])
    expect(echecsExecution(execution({ result: 'failed', message: 'stockage injoignable' }))).toEqual(['stockage injoignable'])
    expect(echecsExecution(execution())).toEqual([])
    expect(integrite(instantane({ verification: 'failed', verification_message: '2 blocs manquants' }))).toEqual({ label: 'Échec : 2 blocs manquants', tone: 'dgr' })
    expect(integrite(instantane()).tone).toBe('')
  })

  it('résume les backups pour la vue d’ensemble, sans casser sans destination', () => {
    expect(resumeVueSauvegardes(null)).toBeNull()
    expect(resumeVueSauvegardes(resumeB({ destination: destination({ configured: false }) }))?.tone).toBe('att')
    const ok = resumeVueSauvegardes(resumeB({ targets: [cible({ last_run: execution(), last_snapshot: instantane() }), cible({ id: 2, name: 'etat', last_snapshot: instantane({ date: '2026-12-01T04:00:00Z' }) })] }))
    expect(ok?.tone).toBe('ok')
    expect(ok?.detail).toBe('12 instantanés · 184 Go')
    expect(ok?.titre).toContain('Dernier backup')
    const ko = resumeVueSauvegardes(resumeB({ targets: [cible({ name: 'volumes', last_run: execution({ result: 'failed' }), last_snapshot: instantane() })] }))
    expect(ko).toMatchObject({ tone: 'dgr', detail: 'Dernière exécution en échec : volumes' })
    expect(resumeVueSauvegardes(resumeB())?.titre).toBe('Aucun instantané')
    expect(enActivite(resumeB())).toBe(false)
    expect(enActivite(resumeB({ activity: { kind: 'verify', id: null, target: 'pg', snapshot: 's1', started_at: '2026-12-01T03:00:00Z' } }))).toBe(true)
  })

  it('n’offre que la copie pour l’état et n’envoie la restauration qu’avec le nom retapé', () => {
    expect(modesRestauration('etat')).toEqual(['copy'])
    expect(modesRestauration('volume')).toEqual(['original', 'copy'])
    expect(demandeRestauration('estompe', 'original', 'x', 'estomp')).toBeNull()
    expect(demandeRestauration('estompe', 'original', 'x', 'estompe')).toEqual({ element: 'estompe', mode: 'original', confirm: true, confirm_name: 'estompe' })
    expect(demandeRestauration('estompe', 'copy', ' estompe_test ', 'estompe')).toEqual({ element: 'estompe', mode: 'copy', copy_name: 'estompe_test', confirm: true, confirm_name: 'estompe' })
    expect(demandeRestauration('estompe', 'copy', '  ', 'estompe')).toEqual({ element: 'estompe', mode: 'copy', confirm: true, confirm_name: 'estompe' })
  })

  it('valide le formulaire d’une cible et construit son corps', () => {
    const f = { ...formCible(), name: 'pg', key: 'PGPASS', databases: 'estompe, aegis' }
    expect(validerCible(f)).toEqual([])
    expect(corpsCible(f)).toEqual({ name: 'pg', kind: 'postgres', enabled: true, schedule: '0 3 * * *', retention: { hourly: 0, daily: 7, weekly: 4, monthly: 6 }, postgres: { host: 'postgres-main', port: 5432, network: 'postgres-net', image: 'postgres:17-alpine', user: 'postgres', password: { scope: 'commun', key: 'PGPASS' }, databases: ['estompe', 'aegis'] } })
    expect(validerCible({ ...f, name: 'a b' })).toHaveLength(1)
    expect(validerCible({ ...f, key: '' })).toHaveLength(1)
    expect(validerCible({ ...f, schedule: '0 3 * *' })).toHaveLength(1)
    expect(corpsCible({ ...f, schedule: '  ' }).schedule).toBeNull()
    expect(validerCible({ ...f, retention: { hourly: 1001, daily: 0, weekly: 0, monthly: 0 } })).toHaveLength(1)
    expect(validerCible({ ...f, port: 0, databases: '1abc' })).toHaveLength(2)
    const v = { ...formCible(), name: 'vols', kind: 'volumes' as const, volumes: [{ name: 'media', pause: true }, { name: '', pause: false }] }
    expect(validerCible(v)).toEqual([])
    expect(corpsCible(v)).toMatchObject({ kind: 'volumes', volumes: [{ name: 'media', pause: true }] })
    expect(corpsCible(v)).not.toHaveProperty('postgres')
    expect(validerCible({ ...v, volumes: [{ name: '', pause: false }] })).toEqual(['Au moins un volume.'])
    expect(validerCible({ ...v, volumes: [{ name: 'a', pause: false }, { name: 'a', pause: true }] })).toEqual(['Volumes en double : a.'])
    const e = { ...formCible(), name: 'etat', kind: 'etat' as const }
    expect(corpsCible(e)).toEqual({ name: 'etat', kind: 'etat', enabled: true, schedule: '0 3 * * *', retention: { hourly: 0, daily: 7, weekly: 4, monthly: 6 } })
    expect(formCible(cible({ postgres: { ...cible().postgres!, databases: ['a', 'b'] } })).databases).toBe('a, b')
  })

  it('valide la destination : secret requis la première fois seulement, jamais renvoyé vide', () => {
    const f = { ...formDestination(destination()), secret_access_key: '' }
    expect(validerDestination(f, true)).toEqual([])
    expect(validerDestination(f, false)).toEqual(['Secret d’accès requis à la première configuration.'])
    expect(corpsDestination(f)).toEqual({ endpoint: 'https://s3.gra.io.cloud.ovh.net', region: 'gra', bucket: 'plbls-backups', prefix: 'quai', access_key_id: 'AK' })
    expect(validerDestination({ ...f, endpoint: 'http://s3.example' }, true)).toHaveLength(1)
    expect(validerDestination({ ...f, endpoint: 'https://s3.example/chemin' }, true)).toHaveLength(1)
    expect(validerDestination({ ...f, bucket: 'Majuscules' }, true)).toHaveLength(1)
    const cle = btoa(String.fromCharCode(...Array.from({ length: 32 }, (_, i) => i)))
    expect(cleBackupValide(cle)).toBe(true)
    expect(cleBackupValide(btoa('trop court'))).toBe(false)
    expect(validerDestination({ ...f, backup_key: 'pas une clé' }, true)).toEqual(['Clé de backup : 32 octets en base64.'])
    expect(corpsDestination({ ...f, secret_access_key: 's3cret', backup_key: ` ${cle} ` })).toMatchObject({ secret_access_key: 's3cret', backup_key: cle })
    expect(formDestination(destination()).secret_access_key).toBe('')
  })
})

describe('quai : DNS', () => {
  it('décrit l’IP, le TTL, le mode et l’état DNS d’une route', () => {
    expect([sourceIp('config'), sourceIp('detected'), sourceIp('none')]).toEqual(['configurée', 'détectée', 'inconnue'])
    expect([ttlDns(1), ttlDns(300), ttlDns(3600), ttlDns(90)]).toEqual(['Auto', '5 min', '1 h', '90 s'])
    expect([modeDns(true).label, modeDns(false).label, modeDns(null).label]).toEqual(['Proxied', 'DNS seul', '—'])
    expect(dnsRoute(route({}))).toEqual({ label: 'Non géré', tone: '' })
    expect(dnsRoute(route({ dns: null })).label).toBe('Non géré')
    expect(dnsRoute(route({ dns: { managed: false, proxied: true } })).label).toBe('Non géré')
    expect(dnsRoute(route({ dns: { managed: true, proxied: true } }))).toEqual({ label: 'Quai · proxied', tone: 'ok' })
    expect(dnsRoute(route({ dns: { managed: true, proxied: false } })).label).toBe('Quai · DNS seul')
  })

  it('filtre les enregistrements par texte et par gestion, triés par nom puis type', () => {
    const liste = [rec({ id: '1', name: 'b.plbls.fr', type: 'AAAA', content: '2001:db8::1' }), rec({ id: '2', name: 'b.plbls.fr', type: 'A', managed: true, services: ['estompe'] }), rec({ id: '3', name: 'a.plbls.fr', type: 'TXT', content: 'v=spf1', proxied: null })]
    expect(filtrerEnregistrements(liste, '', false).map((r) => r.id)).toEqual(['3', '2', '1'])
    expect(filtrerEnregistrements(liste, '', true).map((r) => r.id)).toEqual(['2'])
    expect(filtrerEnregistrements(liste, 'TXT', false).map((r) => r.id)).toEqual(['3'])
    expect(filtrerEnregistrements(liste, 'b.plbls estompe', false).map((r) => r.id)).toEqual(['2'])
    expect(filtrerEnregistrements(liste, '2001:db8', true)).toEqual([])
  })

  it('résume un plan et montre l’ancien contenu des enregistrements remplacés', () => {
    const p = planDns({
      records: [rec({ id: 'x', content: '198.51.100.1', proxied: true })],
      plan: [{ action: 'update', type: 'A', content: '203.0.113.7', record_id: 'x', unmanaged: true }, { action: 'create', type: 'AAAA', content: '2001:db8::7', record_id: null, unmanaged: false }],
      needs_confirm: true,
    })
    expect(lignesPlan(p)).toEqual([
      { action: 'update', label: 'Modifier', tone: 'info', type: 'A', contenu: '203.0.113.7', ancien: '198.51.100.1 (proxied)', nonGere: true },
      { action: 'create', label: 'Créer', tone: 'ok', type: 'AAAA', contenu: '2001:db8::7', ancien: null, nonGere: false },
    ])
    expect(resumePlan(p)).toBe('1 enregistrement à créer, 1 enregistrement à modifier dans plbls.fr.')
    expect(remplacementsNonGeres(p)).toEqual(['A 198.51.100.1 (proxied) → 203.0.113.7'])
    expect(resumePlan(planDns({ plan: [{ action: 'unchanged', type: 'A', content: '203.0.113.7', record_id: 'x', unmanaged: false }] }))).toBe('Déjà à jour dans plbls.fr.')
    expect(resumePlan(planDns({ zone: null }))).toBe('Aucune zone Cloudflare ne contient app.plbls.fr.')
    expect(lignesPlan(planDns({ records: [rec({ id: 'c', type: 'CNAME', content: 'ailleurs.fr', proxied: null })], plan: [{ action: 'update', type: 'A', content: '203.0.113.7', record_id: 'c', unmanaged: true }] }))[0].ancien).toBe('CNAME ailleurs.fr')
  })

  it('traduit le résultat DNS d’une création de route', () => {
    expect(messageResultatDns({ result: 'created', message: null, warnings: [] })).toEqual({ texte: 'Enregistrement DNS créé.', tone: 'ok' })
    expect(messageResultatDns({ result: 'needs_confirm', message: null, warnings: [] }).tone).toBe('att')
    expect(messageResultatDns({ result: 'not_configured', message: 'pas de jeton', warnings: [] })).toEqual({ texte: 'pas de jeton', tone: 'att' })
    expect(messageResultatDns({ result: 'error', message: null, warnings: [] }).tone).toBe('dgr')
    expect(resultatDnsDeRoute({ ...route({}), dns: { result: 'unchanged', message: null, warnings: [] } })?.result).toBe('unchanged')
    expect(resultatDnsDeRoute({ ...route({}), dns: { managed: true, proxied: false } })).toBeNull()
    expect(resultatDnsDeRoute(route({}))).toBeNull()
  })
})

describe('quai : client de l’API', () => {
  afterEach(() => vi.unstubAllGlobals())

  it('appelle les routes de Quai avec le bon verbe et le bon corps', async () => {
    const appels: [string, string, unknown][] = []
    vi.stubGlobal('fetch', vi.fn(async (url: string, init: RequestInit) => {
      appels.push([init.method ?? 'GET', url, init.body ? JSON.parse(String(init.body)) : undefined])
      expect(init.credentials).toBe('include')
      return new Response(JSON.stringify({}), { status: 200, headers: { 'Content-Type': 'application/json' } })
    }))
    await quaiApi.me()
    await quaiApi.deployer('estompe web', 'v2')
    await quaiApi.revenir('web', 7)
    await quaiApi.annuler('web', 8)
    await quaiApi.reveler('commun', 'API_KEY')
    await quaiApi.ajouter([{ op: 'delete', scope: 'web', key: 'A' }])
    await quaiApi.appliquer(true)
    await quaiApi.apercu({ scope: 'web', text: 'A=1', detect_secrets: false })
    await quaiApi.abandonner()
    await quaiApi.journal(12, 'service:web')
    await quaiApi.reprendre('web')
    await quaiApi.rendre('web')
    await quaiApi.liberer('web')
    await quaiApi.apercuCompose({ compose: 'c', project: 'plbls', from_containers: true, prefix: '' })
    await quaiApi.importerCompose({ compose: 'c', from_containers: false, prefix: '', decisions: { services: { redis: 'create' }, variables: {} } })
    await quaiApi.configurerDestination({ endpoint: 'https://s3.example', region: 'gra', bucket: 'b', prefix: '', access_key_id: 'AK' })
    await quaiApi.revelerCleBackup()
    await quaiApi.modifierCible(3, { enabled: false, schedule: null, retention: { hourly: 0, daily: 1, weekly: 0, monthly: 0 } })
    await quaiApi.supprimerCible(3)
    await quaiApi.lancerCible(3)
    await quaiApi.executions('pg', 9)
    await quaiApi.instantanes('pg')
    await quaiApi.verifier('20261201T030000Z-abcd0123')
    await quaiApi.restaurer('s1', { element: 'estompe', mode: 'copy', confirm: true, confirm_name: 'estompe' })
    await quaiApi.relireInstantanes()
    await quaiApi.deployer('web', 'v3', 'sha256:abc')
    await quaiApi.tags('estompe web')
    await quaiApi.associerImage('web', 'ghcr.io/plblsfr/web')
    await quaiApi.registre()
    await quaiApi.connecterRegistre('ghp_x', '')
    await quaiApi.imagesRegistre()
    await quaiApi.nettoyer(3, true)
    await quaiApi.nettoyer(null, false)
    await quaiApi.dns()
    await quaiApi.dnsEnregistrements('plbls.fr')
    await quaiApi.dnsPlan('app.plbls.fr', true)
    await quaiApi.dnsPlan('app.plbls.fr')
    await quaiApi.dnsAppliquer('app.plbls.fr', { proxied: false, confirm: true })
    await quaiApi.dnsRetirer('app.plbls.fr')
    await quaiApi.creerRoute({ domain: 'app.plbls.fr', service: 'web', port: 8080, dns: { proxied: true, confirm: false } })
    await quaiApi.supprimerRoute(4)
    expect(appels).toEqual([
      ['GET', '/me', undefined],
      ['POST', '/services/estompe%20web/deployments', { tag: 'v2' }],
      ['POST', '/services/web/deployments/7/rollback', {}],
      ['POST', '/services/web/deployments/8/cancel', {}],
      ['POST', '/vault/scopes/commun/API_KEY/reveal', { confirm: true }],
      ['POST', '/vault/draft', { operations: [{ op: 'delete', scope: 'web', key: 'A' }] }],
      ['POST', '/vault/draft/apply', { redeploy: true }],
      ['POST', '/vault/import/preview', { scope: 'web', text: 'A=1', detect_secrets: false }],
      ['DELETE', '/vault/draft', undefined],
      ['GET', '/audit?limit=50&before=12&target=service%3Aweb', undefined],
      ['POST', '/services/web/takeover', {}],
      ['POST', '/services/web/handback', {}],
      ['POST', '/services/web/release-origin', {}],
      ['POST', '/import/compose/preview', { compose: 'c', project: 'plbls', from_containers: true, prefix: '' }],
      ['POST', '/import/compose', { compose: 'c', from_containers: false, prefix: '', decisions: { services: { redis: 'create' }, variables: {} } }],
      ['PUT', '/backups/destination', { endpoint: 'https://s3.example', region: 'gra', bucket: 'b', prefix: '', access_key_id: 'AK' }],
      ['POST', '/backups/key/reveal', { confirm: true }],
      ['PUT', '/backups/targets/3', { enabled: false, schedule: null, retention: { hourly: 0, daily: 1, weekly: 0, monthly: 0 } }],
      ['DELETE', '/backups/targets/3', undefined],
      ['POST', '/backups/targets/3/run', {}],
      ['GET', '/backups/runs?limit=20&target=pg&before=9', undefined],
      ['GET', '/backups/snapshots?target=pg', undefined],
      ['POST', '/backups/snapshots/20261201T030000Z-abcd0123/verify', {}],
      ['POST', '/backups/snapshots/s1/restore', { element: 'estompe', mode: 'copy', confirm: true, confirm_name: 'estompe' }],
      ['POST', '/backups/snapshots/refresh', {}],
      ['POST', '/services/web/deployments', { tag: 'v3', digest: 'sha256:abc' }],
      ['GET', '/services/estompe%20web/tags', undefined],
      ['PUT', '/services/web/image', { image: 'ghcr.io/plblsfr/web' }],
      ['GET', '/registry', undefined],
      ['PUT', '/registry', { token: 'ghp_x' }],
      ['GET', '/registry/images', undefined],
      ['POST', '/images/prune', { keep: 3, dry_run: true }],
      ['POST', '/images/prune', { dry_run: false }],
      ['GET', '/dns', undefined],
      ['GET', '/dns/zones/plbls.fr/records', undefined],
      ['GET', '/dns/domains/app.plbls.fr?proxied=true', undefined],
      ['GET', '/dns/domains/app.plbls.fr', undefined],
      ['PUT', '/dns/domains/app.plbls.fr', { proxied: false, confirm: true }],
      ['DELETE', '/dns/domains/app.plbls.fr', undefined],
      ['POST', '/routes', { domain: 'app.plbls.fr', service: 'web', port: 8080, dns: { proxied: true, confirm: false } }],
      ['DELETE', '/routes/4', undefined],
    ])
  })

  it('remonte le code d’erreur de Quai', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => new Response(JSON.stringify({ error: 'deployment_in_progress', message: 'un déploiement est en cours' }), { status: 409, headers: { 'Content-Type': 'application/json' } })))
    await expect(quaiApi.deployer('web', 'v2')).rejects.toMatchObject({ status: 409, code: 'deployment_in_progress' })
    vi.stubGlobal('fetch', vi.fn(async () => new Response(JSON.stringify({ error: 'dns_record_unmanaged', message: 'enregistrement non géré' }), { status: 409, headers: { 'Content-Type': 'application/json' } })))
    await expect(quaiApi.dnsAppliquer('app.plbls.fr', { proxied: false, confirm: false })).rejects.toMatchObject({ status: 409, code: 'dns_record_unmanaged' })
  })

  it('envoie un dump d’initialisation en corps brut, sans le passer en JSON', async () => {
    const vus: { url: string; init: RequestInit }[] = []
    vi.stubGlobal('fetch', vi.fn(async (url: string, init: RequestInit) => {
      vus.push({ url, init })
      return init.method === 'DELETE' ? new Response(null, { status: 204 }) : new Response(JSON.stringify({ filename: 'prod.sql' }), { status: 200, headers: { 'Content-Type': 'application/json' } })
    }))
    const f = new File(['CREATE DATABASE app;\n'], 'prod base.sql.gz', { type: '' })
    await expect(quaiApi.envoyerDump('pg main', f)).resolves.toEqual({ filename: 'prod.sql' })
    expect(vus[0].url).toBe('/services/pg%20main/init-dump?filename=prod%20base.sql.gz')
    expect(vus[0].init.method).toBe('PUT')
    expect(vus[0].init.body).toBe(f)
    expect((vus[0].init.headers as Record<string, string>)['Content-Type']).toBe('application/octet-stream')
    await quaiApi.dumpInit('pg')
    await expect(quaiApi.supprimerDump('pg')).resolves.toBeUndefined()
    expect(vus.slice(1).map((v) => [v.init.method, v.url])).toEqual([['GET', '/services/pg/init-dump'], ['DELETE', '/services/pg/init-dump']])
  })

  it('reconnaît une image PostgreSQL et un fichier de dump', () => {
    for (const i of ['postgres', 'postgres', 'docker.io/library/postgres', 'bitnami/postgresql', 'postgis/postgis', ' Postgres ']) expect(imagePostgres(i), i).toBe(true)
    for (const i of ['redis', 'ghcr.io/plblsfr/postgres-exporter', 'pgadmin', '']) expect(imagePostgres(i), i).toBe(false)
    for (const n of ['prod.sql', 'prod.SQL.GZ', 'dumpall.gz']) expect(fichierDumpAccepte(n), n).toBe(true)
    for (const n of ['prod.dump', 'prod.tar', 'sql']) expect(fichierDumpAccepte(n), n).toBe(false)
  })

  it('accepte la déconnexion du registre sans corps de réponse', async () => {
    vi.stubGlobal('fetch', vi.fn(async (_url: string, init: RequestInit) => { expect(init.method).toBe('DELETE'); return new Response(null, { status: 204 }) }))
    await expect(quaiApi.deconnecterRegistre()).resolves.toBeUndefined()
  })
})

describe('quai : mise à jour', () => {
  const vue = (m: Partial<EtatMiseAJour> = {}): EtatMiseAJour => ({
    current: '0.1.0', target: 'x86_64-unknown-linux-musl', enabled: true, disabled_reason: null, latest: null, releases: [], checked_at: null, check_error: null, in_progress: null, history: [], ...m,
  })
  const ligne = (state: string) => ({ id: 1, from: '0.1.0', to: '0.2.0', sub: 's', name: 'n', started_at: '2026-12-01T10:00:00Z', finished_at: null, state, step: null, proxy: null, message: null, state_copy: null })

  it('nomme les étapes, les états et le sort du proxy', () => {
    expect(etapeMaj('copie_etat')).toBe('Copie de l’état')
    expect(etapeMaj('inconnue')).toBe('inconnue')
    expect(etapeMaj(null)).toBe('')
    expect(etatMaj('annulee')).toBe('Annulée, version précédente rétablie')
    expect(proxyMaj('non_demarre')).toBe('non démarré')
    expect(proxyMaj(null)).toBe('')
  })

  it('considère la mise à jour en cours tant que Quai n’a pas confirmé la nouvelle version', () => {
    expect(majEnCours(null)).toBe(false)
    expect(majEnCours(vue())).toBe(false)
    expect(majEnCours(vue({ in_progress: { id: 1, to: '0.2.0', step: 'extraction', started_at: '' } }))).toBe(true)
    expect(majEnCours(vue({ history: [ligne('redemarrage')] }))).toBe(true)
    expect(majEnCours(vue({ history: [ligne('reussie'), ligne('echec')] }))).toBe(false)
  })

  it('envoie la version demandée avec la confirmation', async () => {
    vi.stubGlobal('fetch', vi.fn(async (_url: string, init: RequestInit) => {
      expect(init.method).toBe('POST')
      expect(JSON.parse(String(init.body))).toEqual({ version: '0.2.0', confirm: true })
      return new Response(JSON.stringify({ in_progress: { id: 3, to: '0.2.0', step: 'telechargement', started_at: '' } }), { status: 202, headers: { 'content-type': 'application/json' } })
    }))
    await expect(quaiApi.mettreAJour('0.2.0')).resolves.toMatchObject({ in_progress: { id: 3 } })
  })
})
