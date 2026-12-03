import { describe, expect, it } from 'vitest'
import { champErreurServeur, cleSecrete, composeComplet, definitionDuFormulaire, formulaireDepuisCompose, formulaireService, referencesCoffre, volumesNonPartageables, nomServiceValide, validerService, variablesSecretes, type DefinitionService, type FormService } from './definition'
import type { Service, ServiceImport } from './quai'

const ref = (nom: string) => `\${${nom}}`
const complete: DefinitionService = {
  name: 'web',
  image: 'ghcr.io/plblsfr/web',
  tag: 'v1.2.0',
  command: ['serve', '--port', ref('PORT'), ''],
  env: { RUST_LOG: 'info', DATABASE_URL: `postgres://web:${ref('DB_PASSWORD')}@pg/web` },
  volumes: [{ source: 'web-data', target: '/data', read_only: false }, { source: '/srv/web/conf', target: '/etc/web', read_only: true }],
  networks: ['plbls', 'interne'],
  ports: [{ host: 8080, container: 80, protocol: 'tcp', ip: '127.0.0.1' }, { host: 50000, container: 50000, protocol: 'udp', ip: '0.0.0.0', host_end: 50100, container_end: 50100 }],
  healthcheck: { test: ['HTTP', '80', '/health'], interval_s: 15, timeout_s: 5, retries: 3, start_period_s: 20 },
  strategy: 'recreation',
  restart: 'always',
  stop_timeout_s: 20,
  drain_timeout_s: 30,
  cap_drop: ['ALL'],
  cap_add: ['NET_BIND_SERVICE'],
  no_new_privileges: true,
  read_only: true,
  tmpfs: ['/tmp:size=64m,mode=1777', '/run'],
  user: '1000:1000',
  files: [{ target: '/etc/web/web.toml', content: 'port = 80\n', mode: 0o440 }, { target: '/etc/web/vide', content: '' }],
  depends_on: [{ service: 'pg', condition: 'healthy' }, { service: 'redis', condition: 'started' }],
  origin: { project: 'plbls', service: 'web' },
}

const relue = (d: Partial<DefinitionService> | Partial<Service>) => definitionDuFormulaire(formulaireService(d))
const valide = (f: Partial<FormService> = {}) => ({ ...formulaireService({ name: 'web', image: 'ghcr.io/plblsfr/web', tag: 'v1' }), ...f })
const champs = (f: FormService, creation = true) => validerService(f, creation).map((e) => e.champ)

describe('quai : formulaire d’un service', () => {
  it('relit puis réécrit une définition complète à l’identique', () => {
    expect(relue(complete)).toEqual(complete)
    for (const genre of [['CMD', 'curl', '-f', 'http://localhost/'], ['CMD-SHELL', 'pg_isready -U postgres'], ['TCP', '6379'], ['HTTP', '8080']]) {
      const d = { ...complete, healthcheck: { test: genre, interval_s: 10, timeout_s: 5, retries: 3, start_period_s: 0 } }
      expect(relue(d)).toEqual(d)
    }
  })

  it('n’ajoute aucun champ absent de la définition', () => {
    expect(relue({ name: 'redis', image: 'redis', tag: '7-alpine' })).toEqual({ name: 'redis', image: 'redis', tag: '7-alpine' })
    expect(relue({ name: 'r', image: 'redis', tag: '7', healthcheck: { test: ['TCP', '6379'] }, ports: [{ host: 6379, container: 6379 }], volumes: [{ source: 'r', target: '/data' }], depends_on: [{ service: 'x' }] }))
      .toEqual({ name: 'r', image: 'redis', tag: '7', healthcheck: { test: ['TCP', '6379'] }, ports: [{ host: 6379, container: 6379 }], volumes: [{ source: 'r', target: '/data' }], depends_on: [{ service: 'x' }] })
    expect(relue({ name: 'r', image: 'redis', tag: '7', env: {}, volumes: [], networks: [], ports: [], strategy: 'recreation', restart: 'unless-stopped' }))
      .toEqual({ name: 'r', image: 'redis', tag: '7', env: {}, volumes: [], networks: [], ports: [], strategy: 'recreation', restart: 'unless-stopped' })
  })

  it('ne garde de la réponse de GET /services/{name} que la définition', () => {
    const s: Service = { ...complete, command: null, healthcheck: null, strategy: 'bleu-vert', ports: [], desired_state: 'running', created_at: 'x', updated_at: 'y', containers: [], legacy_containers: [] } as Service
    const d = relue(s)
    expect(d).not.toHaveProperty('desired_state')
    expect(d).not.toHaveProperty('containers')
    expect(d).not.toHaveProperty('command')
    expect(d).not.toHaveProperty('healthcheck')
    expect(d.origin).toEqual({ project: 'plbls', service: 'web' })
  })

  it('écrit une saisie neuve sans les lignes vides ni les réglages par défaut', () => {
    const f = valide({ env: [{ cle: ' A ', valeur: ' 1 ' }, { cle: '', valeur: '' }], reseaux: ['plbls', ' '], ports: [{ ip: '', host: 8080, container: 80, host_end: null, container_end: null }, { ip: '', host: null, container: null, host_end: null, container_end: null }], commande: ['', ''] })
    f.sonde = { ...f.sonde, genre: 'HTTP', port: 80, chemin: '' }
    f.fichiers = [{ target: '/etc/a', content: 'x', mode: '' }]
    expect(definitionDuFormulaire(f)).toEqual({ name: 'web', image: 'ghcr.io/plblsfr/web', tag: 'v1', env: { A: ' 1 ' }, networks: ['plbls'], ports: [{ host: 8080, container: 80 }], healthcheck: { test: ['HTTP', '80'] }, files: [{ target: '/etc/a', content: 'x' }] })
    f.strategie = 'bleu-vert'
    f.redemarrage = 'no'
    f.sans_nouveaux_privileges = true
    f.fichiers[0].mode = '400'
    expect(definitionDuFormulaire(f)).toMatchObject({ strategy: 'bleu-vert', restart: 'no', no_new_privileges: true, files: [{ target: '/etc/a', content: 'x', mode: 0o400 }] })
  })

  it('reprend les règles simples du serveur', () => {
    expect(validerService(valide(), true)).toEqual([])
    expect(validerService(formulaireService(complete), false)).toEqual([])
    expect(nomServiceValide('estompe-web')).toBe(true)
    for (const n of ['', '-web', 'web-', 'Web', 'commun', 'a'.repeat(49), 'web_1']) expect(nomServiceValide(n), n).toBe(false)
    expect(champs(valide({ nom: 'Web' }))).toEqual(['nom'])
    expect(champs(valide({ nom: 'Web' }), false)).toEqual([])
    expect(champs(valide({ image: 'ghcr.io/plblsfr/web:v1' }))).toEqual(['image'])
    expect(champs(valide({ tag: '-v1' }))).toEqual(['tag'])
    expect(champs(valide({ ports: [{ ip: '', host: 0, container: 80, host_end: null, container_end: null }] }))).toEqual(['ports'])
    expect(champs(valide({ ports: [{ ip: '', host: 80, container: 80, host_end: null, container_end: null }, { ip: '', host: 80, container: 81, host_end: null, container_end: null }] }))).toEqual(['ports'])
    expect(champs(valide({ ports: [{ ip: '', host: 80, container: 80, host_end: 90, container_end: 95, protocol: 'udp' }] }))).toEqual(['ports'])
    expect(champs(valide({ ports: [{ ip: '', host: 80, container: 80, host_end: null, container_end: null }], strategie: 'bleu-vert' }))).toEqual(['strategie'])
    expect(champs(valide({ volumes: [{ source: '/', target: '/data' }] }))).toEqual(['volumes'])
    expect(champs(valide({ volumes: [{ source: 'pg-data', target: '/var/lib/postgresql' }], strategie: 'bleu-vert' }))).toEqual(['strategie'])
    expect(champs(valide({ volumes: [{ source: '/srv/medias', target: '/srv/medias', read_only: true }, { source: 'cache', target: '/tmp/c', shared: true }], strategie: 'bleu-vert' }))).toEqual([])
    expect(volumesNonPartageables(valide({ volumes: [{ source: 'a', target: '/a' }, { source: '', target: '' }, { source: 'b', target: '/b', shared: true }] }))).toEqual(['a'])
    expect(definitionDuFormulaire(formulaireService({ name: 'c', image: 'x', tag: '1', volumes: [{ source: 'cache', target: '/tmp/c', shared: true }, { source: 'd', target: '/d' }] })).volumes).toEqual([{ source: 'cache', target: '/tmp/c', shared: true }, { source: 'd', target: '/d' }])
    expect(champs(valide({ volumes: [{ source: '/var/run/docker.sock', target: '/var/run/docker.sock' }] }))).toEqual(['volumes'])
    expect(champs(valide({ volumes: [{ source: '/run/docker.sock/', target: '/s' }] }))).toEqual(['volumes'])
    expect(champs(valide({ volumes: [{ source: 'data', target: '/' }] }))).toEqual(['volumes'])
    expect(champs(valide({ volumes: [{ source: 'data', target: '/d' }, { source: 'autre', target: '/d/' }] }))).toEqual(['volumes'])
    expect(champs(valide({ reseaux: ['host'] }))).toEqual(['reseaux'])
    expect(champs(valide({ env: [{ cle: '1A', valeur: '' }, { cle: 'B', valeur: ref('B:-x') }] }))).toEqual(['env', 'env'])
    expect(champs(valide({ delai_arret_s: 601, delai_drainage_s: 3601 }))).toEqual(['delais', 'delais'])
    expect(champs(valide({ cap_drop: ['all'], tmpfs: ['tmp'], utilisateur: 'root:root:x' }))).toEqual(['durcissement', 'durcissement', 'durcissement'])
    expect(champs(valide({ fichiers: [{ target: '/etc/', content: '', mode: '9' }] }))).toEqual(['fichiers', 'fichiers'])
    expect(champs(valide({ dependances: [{ service: 'web' }] }))).toEqual(['dependances'])
    const sonde = valide()
    sonde.sonde = { ...sonde.sonde, genre: 'HTTP', port: null, chemin: 'health' }
    expect(champs(sonde)).toEqual(['sonde', 'sonde'])
    sonde.sonde = { ...sonde.sonde, genre: 'CMD', arguments: [''] }
    expect(champs(sonde)).toEqual(['sonde'])
  })

  it('range l’erreur du serveur sous le bon champ', () => {
    expect(champErreurServeur('service_exists', 'le service web existe déjà')).toBe('nom')
    expect(champErreurServeur('invalid', 'name : 1 à 48 caractères')).toBe('nom')
    expect(champErreurServeur('invalid', 'image invalide : X')).toBe('image')
    expect(champErreurServeur('invalid', 'env DB : interpolation : « } » manquante')).toBe('env')
    expect(champErreurServeur('invalid', 'ports : port 80 publié deux fois')).toBe('ports')
    expect(champErreurServeur('invalid', 'strategy bleu-vert : pas de port publié')).toBe('strategie')
    expect(champErreurServeur('invalid', 'healthcheck : port de 1 à 65535 attendu')).toBe('sonde')
    expect(champErreurServeur('invalid', 'tmpfs : chemin absolu attendu (x)')).toBe('durcissement')
    expect(champErreurServeur('invalid', 'définition : unknown field `desired_state`')).toBe('general')
  })

  it('repère les variables qui ont l’air de secrets', () => {
    expect(cleSecrete('API_TOKEN')).toBe(true)
    expect(cleSecrete('RUST_LOG')).toBe(false)
    expect(variablesSecretes(valide({ env: [{ cle: 'DB_PASSWORD', valeur: 'x' }, { cle: 'PORT', valeur: '80' }] }))).toEqual(['DB_PASSWORD'])
  })
})

describe('quai : formulaire depuis un compose', () => {
  it('complète le bloc d’un seul service en compose', () => {
    expect(composeComplet('redis:\n  image: redis:8-alpine\n\n  restart: always')).toBe('services:\n  redis:\n    image: redis:8-alpine\n\n    restart: always')
    const entier = 'name: plbls\nservices:\n  redis:\n    image: redis'
    expect(composeComplet(entier)).toBe(entier)
    expect(composeComplet('  ')).toBe('  ')
  })

  it('pré-remplit le formulaire avec la définition proposée, sous le nom Quai ou le nom gardé', () => {
    const x: ServiceImport = {
      name: 'redis', compose_service: 'redis', status: 'new', errors: [], default_decision: 'create', differences: [], env_file: false, container: null,
      variables: { own: [], inherited: [], receives: [] }, desired_state: 'stopped',
      definition: { image: 'redis', tag: '8-alpine', command: ['redis-server', '--requirepass', ref('REDIS_PASSWORD'), '$${PAS_UNE_REF}'], env: { A: `x-${ref('SECRET_A')}`, B: 'b' }, networks: ['redis'], no_new_privileges: true, origin: { project: 'plbls', service: 'redis' } },
    }
    const f = formulaireDepuisCompose(x)
    expect([f.nom, f.image, f.tag, f.reseaux, f.sans_nouveaux_privileges]).toEqual(['redis', 'redis', '8-alpine', ['redis'], true])
    expect(definitionDuFormulaire(f).origin).toEqual({ project: 'plbls', service: 'redis' })
    expect(formulaireDepuisCompose(x, 'cache').nom).toBe('cache')
    expect(referencesCoffre(f)).toEqual(['REDIS_PASSWORD', 'SECRET_A'])
  })
})
