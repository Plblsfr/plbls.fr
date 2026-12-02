import { describe, expect, it } from 'vitest'
import {
  analyserSseLogs, barresDisponibilite, certificat, champsLisibles, cibleEvenement, corpsSonde, debit, disponibilite, echelle, etatSonde, etiquetteTemps, formSonde, fusionnerLignes, graduationsTemps, latence,
  libelleEvenement, passeFiltres, plusProche, pourcent, rangNiveau, requeteLogs, resumeSerie, resumeSondes, santeInfo, sondeDuDomaine, toneCertificat, toneDisponibilite, toneSeuil, trace,
  validerRetention, validerSonde, type EvenementSurveillance, type LigneLog, type Sonde,
} from './surveillance'
import { SuiviLogs } from './quai.svelte'

const nb = (s: string) => s.replace(/[  ]/g, ' ')
const ligne = (l: Partial<LigneLog>): LigneLog => ({ id: 1, t: '2026-12-02T10:00:00.123456789Z', container: 'quai-web', stream: 'stdout', level: 'info', message: 'démarré', raw: '{"level":"INFO"}', ...l })
const evt = (e: Partial<EvenementSurveillance>): EvenementSurveillance => ({ at: '2026-12-02T10:00:00Z', kind: 'oom', target: 'service:web', container: 'quai-web', metric: null, value: null, threshold: null, message: 'm', ...e })
const sonde = (s: Partial<Sonde>): Sonde => ({ id: 1, url: 'https://app.plbls.fr/', method: 'GET', expected_status: '2xx,3xx', timeout_ms: 10000, interval_s: 60, keyword: null, failures_before_down: 3, enabled: true, service: null, status: 'up', consecutive_failures: 0, last_check_at: null, certificate_expires_at: null, certificate_days_left: 60, uptime: { '24h': 100, '7d': 99.9, '30d': 99.5 }, created_at: '', updated_at: '', ...s })

describe('surveillance : mise en forme', () => {
  it('écrit tailles, débits, pourcentages, disponibilités et latences', () => {
    expect(nb(debit(1_500_000))).toBe('1,5 Mo/s')
    expect(debit(null)).toBe('—')
    expect(nb(debit(0))).toBe('0 o/s')
    expect(nb(pourcent(23.456))).toBe('23 %')
    expect(nb(pourcent(4.26))).toBe('4,3 %')
    expect(nb(pourcent(0))).toBe('0 %')
    expect(pourcent(undefined)).toBe('—')
    expect(nb(disponibilite(99.95))).toBe('99,95 %')
    expect(nb(disponibilite(100))).toBe('100 %')
    expect(disponibilite(null)).toBe('—')
    expect(latence(245.4)).toBe('245 ms')
    expect(latence(1530)).toBe('1,5 s')
    expect(latence(null)).toBe('—')
    expect(certificat(null)).toBe('—')
    expect(certificat(0)).toBe('expiré')
    expect(certificat(12)).toBe('12 j')
  })

  it('choisit les tons d’après les seuils', () => {
    expect(toneSeuil(95, 90)).toBe('dgr')
    expect(toneSeuil(80, 90)).toBe('att')
    expect(toneSeuil(50, 90)).toBe('')
    expect(toneSeuil(null, 90)).toBe('')
    expect(toneDisponibilite(99.9)).toBe('ok')
    expect(toneDisponibilite(97)).toBe('att')
    expect(toneDisponibilite(80)).toBe('dgr')
    expect(toneDisponibilite(null)).toBe('')
    expect(toneCertificat(30, 14)).toBe('ok')
    expect(toneCertificat(10, 14)).toBe('att')
    expect(toneCertificat(-1, 14)).toBe('dgr')
  })
})

describe('surveillance : courbes et échelles', () => {
  it('arrondit l’échelle à des pas lisibles', () => {
    expect(echelle(100)).toEqual({ max: 100, pas: 25, valeurs: [0, 25, 50, 75, 100] })
    expect(echelle(37)).toEqual({ max: 40, pas: 10, valeurs: [0, 10, 20, 30, 40] })
    expect(echelle(0).max).toBe(1)
    expect(echelle(3_400_000_000).valeurs.at(-1)).toBe(4_000_000_000)
    expect(echelle(0.7).valeurs).toEqual([0, 0.2, 0.4, 0.6, 0.8])
  })

  it('répartit les graduations du temps', () => {
    expect(graduationsTemps(0, 3600, 4)).toEqual([0, 900, 1800, 2700, 3600])
    expect(graduationsTemps(10, 10)).toEqual([10])
    const t = Date.UTC(2026, 11, 2, 7, 40) / 1000
    expect(etiquetteTemps(t, 3600)).not.toMatch(/déc/)
    expect(etiquetteTemps(t, 48 * 3600)).toMatch(/déc\..*:40/)
    expect(etiquetteTemps(t, 7 * 86400)).not.toMatch(/:/)
  })

  it('trace une courbe et la coupe sur un trou de données', () => {
    const c = { debut: 0, fin: 300, max: 100, largeur: 300, hauteur: 100, pas: 60 }
    expect(trace([{ t: 0, v: 0 }, { t: 60, v: 50 }, { t: 120, v: 100 }], c)).toBe('M0.0,100.0L60.0,50.0L120.0,0.0')
    expect(trace([{ t: 0, v: 10 }, { t: 300, v: 10 }], c)).toBe('M0.0,90.0M300.0,90.0')
    expect(trace([{ t: 0, v: 200 }, { t: 60, v: -5 }], c)).toBe('M0.0,0.0L60.0,100.0')
    expect(trace([], c)).toBe('')
  })

  it('trouve le point le plus proche du curseur et résume une série', () => {
    const pts = [{ t: 0 }, { t: 60 }, { t: 120 }]
    expect(plusProche(pts, 80)).toEqual({ t: 60 })
    expect(plusProche([], 10)).toBeNull()
    expect(nb(resumeSerie([{ t: 0, avg: 10, max: 30 }, { t: 60, avg: 20, max: 25 }], pourcent))).toBe('moyenne 15 %, maximum 30 %')
    expect(resumeSerie([], pourcent)).toBe('aucune donnée sur la période')
  })
})

describe('surveillance : évènements et santé', () => {
  it('libelle chaque genre d’évènement', () => {
    expect(libelleEvenement(evt({}))).toEqual({ titre: 'Arrêt faute de mémoire (quai-web)', tone: 'dgr' })
    expect(libelleEvenement(evt({ kind: 'restart', value: 4 })).titre).toBe('Redémarrage de quai-web (4 depuis la création)')
    expect(nb(libelleEvenement(evt({ kind: 'threshold', target: 'host', container: null, metric: 'disk:/', value: 93.2, threshold: 90 })).titre)).toBe('disque / au-dessus du seuil de 90 % : 93 %')
    expect(libelleEvenement(evt({ kind: 'recovered', metric: 'cpu' })).titre).toBe('CPU revenu sous le seuil')
    expect(libelleEvenement(evt({ kind: 'probe_down' })).tone).toBe('dgr')
    expect(libelleEvenement(evt({ kind: 'probe_up' })).tone).toBe('ok')
    expect(libelleEvenement(evt({ kind: 'certificate_expiring', value: 9 })).titre).toBe('Certificat bientôt expiré (9 j)')
  })

  it('relie la cible à un service ou à une sonde', () => {
    expect(cibleEvenement('host')).toEqual({ label: 'Hôte', service: null, sonde: null })
    expect(cibleEvenement('service:web')).toEqual({ label: 'web', service: 'web', sonde: null })
    expect(cibleEvenement('probe:7')).toEqual({ label: 'Sonde', service: null, sonde: 7 })
  })

  it('libelle l’état de santé', () => {
    expect(santeInfo('unhealthy')).toEqual({ label: 'Santé en échec', tone: 'dgr' })
    expect(santeInfo('running').tone).toBe('ok')
  })
})

describe('surveillance : logs', () => {
  it('analyse les évènements SSE line et dropped', () => {
    expect(analyserSseLogs({ event: 'line', id: '5', data: JSON.stringify(ligne({ id: 5 })) })).toEqual({ genre: 'line', ligne: ligne({ id: 5 }) })
    expect(analyserSseLogs({ event: 'line', data: JSON.stringify({ id: 6, raw: 'brut' }) })).toEqual({ genre: 'line', ligne: { id: 6, raw: 'brut', message: 'brut' } })
    expect(analyserSseLogs({ event: 'dropped', data: '{"count":12}' })).toEqual({ genre: 'dropped', count: 12 })
    expect(analyserSseLogs({ event: 'dropped', data: '{"count":0}' })).toBeNull()
    expect(analyserSseLogs({ event: 'line', data: 'pas du json' })).toBeNull()
    expect(analyserSseLogs({ event: 'autre', data: '{}' })).toBeNull()
  })

  it('filtre par niveau minimal, conteneur et texte', () => {
    const f = { q: '', level: '' as const, container: '' }
    expect(rangNiveau('warn')).toBeGreaterThan(rangNiveau('info'))
    expect(rangNiveau(undefined)).toBe(-1)
    expect(passeFiltres(ligne({}), { ...f, level: 'warn' })).toBe(false)
    expect(passeFiltres(ligne({ level: 'error' }), { ...f, level: 'warn' })).toBe(true)
    expect(passeFiltres(ligne({ level: undefined }), { ...f, level: 'trace' })).toBe(false)
    expect(passeFiltres(ligne({}), { ...f, container: 'autre' })).toBe(false)
    expect(passeFiltres(ligne({}), { ...f, q: 'DÉMARR' })).toBe(true)
    expect(passeFiltres(ligne({}), { ...f, q: 'absent' })).toBe(false)
  })

  it('construit la requête des logs', () => {
    expect(requeteLogs({ q: ' erreur ', level: 'warn', container: 'quai-web', since: '1h' }, { limit: 200, before: undefined })).toBe('?q=erreur&level=warn&container=quai-web&since=1h&limit=200')
    expect(requeteLogs({ q: '', level: '', container: '' })).toBe('')
  })

  it('fusionne sans doublon et garde les dernières lignes', () => {
    const a = [ligne({ id: 1 }), ligne({ id: 2 })]
    expect(fusionnerLignes(a, [ligne({ id: 2 }), ligne({ id: 3 })], 10).map((l) => l.id)).toEqual([1, 2, 3])
    expect(fusionnerLignes(a, [ligne({ id: 3 }), ligne({ id: 4 })], 3).map((l) => l.id)).toEqual([2, 3, 4])
    expect(fusionnerLignes(a, [], 3)).toBe(a)
    expect(champsLisibles({ a: 1 })).toBe('{\n  "a": 1\n}')
    expect(champsLisibles({})).toBe('')
  })

  it('valide la rétention', () => {
    expect(validerRetention(50_000, 7)).toEqual([])
    expect(validerRetention(null, null)).toEqual([])
    expect(validerRetention(10, 120)).toHaveLength(2)
  })

  it('suit le direct, met en attente pendant la pause et compte les lignes perdues', async () => {
    const encodeur = new TextEncoder()
    let pousser: (t: string) => void = () => {}
    let fermer = () => {}
    const suivi = new SuiviLogs(async () => new ReadableStream<Uint8Array>({ start(c) { pousser = (t) => c.enqueue(encodeur.encode(t)); fermer = () => c.close() } }))
    const fini = suivi.suivre('web', { q: '', level: '', container: '' })
    await Promise.resolve()
    await Promise.resolve()
    const sse = (l: LigneLog) => `id: ${l.id}\nevent: line\ndata: ${JSON.stringify(l)}\n\n`
    pousser(sse(ligne({ id: 1 })) + sse(ligne({ id: 2 })))
    await new Promise((r) => setTimeout(r, 0))
    expect(suivi.lignes.map((l) => l.id)).toEqual([1, 2])
    suivi.basculer()
    pousser(sse(ligne({ id: 3 })) + 'event: dropped\ndata: {"count":4}\n\n')
    await new Promise((r) => setTimeout(r, 0))
    expect(suivi.lignes.map((l) => l.id)).toEqual([1, 2])
    expect(suivi.enAttente.map((l) => l.id)).toEqual([3])
    expect(suivi.perdues).toBe(4)
    suivi.basculer()
    expect(suivi.lignes.map((l) => l.id)).toEqual([1, 2, 3])
    expect(suivi.enAttente).toEqual([])
    fermer()
    await fini
    expect(suivi.coupe).not.toBe('')
    expect(suivi.enCours).toBe(false)
  })

  it('arrête le flux quand on quitte l’onglet', async () => {
    let signal: AbortSignal | null = null
    const suivi = new SuiviLogs(async (_s, _f, sig) => { signal = sig; return new ReadableStream<Uint8Array>({ start() {} }) })
    const fini = suivi.suivre('web', { q: '', level: '', container: '' })
    await Promise.resolve()
    suivi.arreter()
    expect((signal as AbortSignal | null)?.aborted).toBe(true)
    expect(suivi.enCours).toBe(false)
    void fini
  })
})

describe('surveillance : sondes', () => {
  it('libelle l’état et résume les sondes', () => {
    expect(etatSonde(sonde({}))).toEqual({ label: 'Disponible', tone: 'ok' })
    expect(etatSonde(sonde({ status: 'down' })).tone).toBe('dgr')
    expect(etatSonde(sonde({ enabled: false, status: 'down' })).label).toBe('Désactivée')
    expect(resumeSondes([sonde({}), sonde({ id: 2, status: 'down', uptime: { '24h': 90, '7d': null, '30d': null } }), sonde({ id: 3, enabled: false })])).toEqual({ total: 2, enPanne: 1, moyenne: 95, certificats: 0, tone: 'dgr' })
    expect(resumeSondes([sonde({ certificate_days_left: 5 })]).tone).toBe('att')
    expect(resumeSondes([]).tone).toBe('')
  })

  it('trouve la sonde d’un domaine', () => {
    const l = [sonde({ id: 1, url: 'https://app.plbls.fr/sante' }), sonde({ id: 2, url: 'https://APP.plbls.fr/' }), sonde({ id: 3, url: 'https://autre.plbls.fr/' })]
    expect(sondeDuDomaine(l, 'app.plbls.fr')?.id).toBe(2)
    expect(sondeDuDomaine(l.slice(0, 1), 'app.plbls.fr')?.id).toBe(1)
    expect(sondeDuDomaine(l, 'x.plbls.fr')).toBeNull()
  })

  it('valide le formulaire et produit le corps', () => {
    expect(validerSonde(formSonde())).toHaveLength(1)
    const f = { ...formSonde(), url: 'https://app.plbls.fr/', keyword: 'Estompe', service: ' web ' }
    expect(validerSonde(f)).toEqual([])
    expect(corpsSonde(f)).toEqual({ url: 'https://app.plbls.fr/', method: 'GET', expected_status: '2xx,3xx', timeout_ms: 10000, interval_s: 60, keyword: 'Estompe', failures_before_down: 3, enabled: true, service: 'web' })
    expect(corpsSonde({ ...f, method: 'HEAD' }).keyword).toBeNull()
    expect(validerSonde({ ...f, url: 'http://app.plbls.fr/' })).toHaveLength(1)
    expect(validerSonde({ ...f, url: 'https://1.2.3.4/' })).toHaveLength(1)
    expect(validerSonde({ ...f, url: 'https://app.plbls.fr:8443/' })).toHaveLength(1)
    expect(validerSonde({ ...f, expected_status: '200, 3xx' })).toEqual([])
    expect(validerSonde({ ...f, expected_status: 'ok' })).toHaveLength(1)
    expect(validerSonde({ ...f, interval_s: 10 })).toHaveLength(2)
    expect(validerSonde({ ...f, method: 'HEAD' })).toEqual(['Le mot-clé demande la méthode GET.'])
    expect(formSonde(sonde({ timeout_ms: 5000, keyword: null })).timeout_s).toBe(5)
  })

  it('range les contrôles horaires en barres', () => {
    const maintenant = Date.parse('2026-12-02T10:30:00Z')
    const b = barresDisponibilite([{ start: '2026-12-02T10:00:00Z', checks: 60, ok: 59, avg_duration_ms: 100 }, { start: '2026-12-02T08:00:00Z', checks: 10, ok: 5, avg_duration_ms: 100 }], 3, maintenant)
    expect(b.map((x) => x.part)).toEqual([50, null, 98.33])
    expect(b.map((x) => x.tone)).toEqual(['dgr', '', 'att'])
    expect(b[1].label).toContain('aucun contrôle')
  })
})
